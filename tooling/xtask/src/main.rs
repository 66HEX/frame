use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    ffi::OsStr,
    fmt,
    fmt::Write as _,
    fs, io,
    io::{Cursor, Read},
    path::{Path, PathBuf},
    process::{Command, ExitCode, Stdio},
};

use frame_updater::{
    PlatformAssetKey, UpdateAsset, UpdateAssetKind, UpdateChannel, UpdateManifest, file_sha256_hex,
    sign_manifest_bytes,
};
use sha2::{Digest, Sha256};
use syn::{
    Expr, ImplItemFn, ItemFn, Lit, UnOp,
    visit::{self, Visit},
};

const CI_WORKFLOW_PATH: &str = ".github/workflows/ci.yml";
const HEVC_COMPARISON_WORKFLOW_PATH: &str = ".github/workflows/hevc-runtime-comparison.yml";
const WEBSITE_WORKFLOW_PATH: &str = ".github/workflows/website.yml";
const DEPENDENCY_REVIEW_WORKFLOW_PATH: &str = ".github/workflows/dependency-review.yml";
const CODEQL_WORKFLOW_PATH: &str = ".github/workflows/codeql.yml";
const RUN_BUNDLING_WORKFLOW_PATH: &str = ".github/workflows/run_bundling.yml";
const RELEASE_WORKFLOW_PATH: &str = ".github/workflows/release.yml";
const PUBLISH_NIXPKGS_WORKFLOW_PATH: &str = ".github/workflows/publish_nixpkgs.yml";
const FLATHUB_MANIFEST_TEMPLATE_PATH: &str = "packaging/flathub/io.github._66HEX.Frame.yml.in";
const FLATHUB_METAINFO_PATH: &str = "packaging/flathub/io.github._66HEX.Frame.metainfo.xml";
const FFMPEG_VERSION: &str = "9.0.2";
const RUST_VERSION: &str = "1.95.0";
const CARGO_BUNDLE_VERSION: &str = "0.11.0";
const CARGO_DENY_VERSION: &str = "0.20.2";
const CARGO_DENY_LINUX_X86_64_SHA256: &str =
    "9f12ed4c49936e09b48bf862b595cde2fe64fcbd9d74dfacac6131ca824c8d5f";
const CARGO_AUDIT_VERSION: &str = "0.22.2";
const CARGO_AUDIT_LINUX_X86_64_SHA256: &str =
    "7fb9497f8594b389e5fce5ef9b92db08432996895b2e0c5a0167a69ed445c428";
const CARGO_CYCLONEDX_VERSION: &str = "0.5.9";
const CARGO_CYCLONEDX_LINUX_X86_64_SHA256: &str =
    "9bd3e599314f50810c9d98b8b68a617ff9d3cc20873968d90b29d121f6b226ff";
const INNO_SETUP_VERSION: &str = "6.7.1";
const NIX_VERSION: &str = "2.35.6";
const APPIMAGETOOL_VERSION: &str = "1.9.1";
const APPIMAGETOOL_X86_64_SHA256: &str =
    "ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0";
const APPIMAGETOOL_AARCH64_SHA256: &str =
    "f0837e7448a0c1e4e650a93bb3e85802546e60654ef287576f46c71c126a9158";
const TAURI_BRIDGE_LATEST_JSON_SHA256: &str =
    "5cb46d105add55f71c24cbdf14433207ca377b11be4acf685acdb84244e98b3c";
const KOMAC_VERSION: &str = "2.16.0";
const KOMAC_LINUX_X86_64_SHA256: &str =
    "7d2707fa6210f2789a3702de49fbd150b736dbf426ee0b9bc8e098736f9fd82d";
const ACTIONLINT_VERSION: &str = "1.7.12";
const ACTIONLINT_LINUX_X86_64_SHA256: &str =
    "8aca8db96f1b94770f1b0d72b6dddcb1ebb8123cb3712530b08cc387b349a3d8";

const ACTION_CACHE_SHA: &str = "55cc8345863c7cc4c66a329aec7e433d2d1c52a9";
const ACTION_CHECKOUT_SHA: &str = "3d3c42e5aac5ba805825da76410c181273ba90b1";
const ACTION_UPLOAD_ARTIFACT_SHA: &str = "cf430e030ddbb5b0abf93d22962f4752f3646cd9";
const ACTION_DOWNLOAD_ARTIFACT_SHA: &str = "9000827ccba6bdab643e8b6fd33ac0654aef8333";
const ACTION_DEPENDENCY_REVIEW_SHA: &str = "bbc44d14a204704ccc493733616cd1e93a0321ec";
const ACTION_CODEQL_SHA: &str = "33d7b85da1a04171e211befe2c739303b9a4c066";
const ACTION_ATTEST_BUILD_PROVENANCE_SHA: &str = "4d101475d8b20a2381f78447822ac1eab6504dd8";
const ACTION_INSTALL_NIX_SHA: &str = "3dc140bfc76c49fbd4dd958429132e3746bcb086";
const ACTION_SETUP_NODE_SHA: &str = "949feb2413d6458794dcd2491c4babbbce0c15c1";
const UBUNTU_ARCHIVE_SELECTION: &str = r"        ubuntu_archive='https://archive.ubuntu.com/ubuntu'
        if ! getent ahosts archive.ubuntu.com >/dev/null; then
          ubuntu_archive='https://mirrors.edge.kernel.org/ubuntu'
        fi";
const UBUNTU_ARCHIVE_SUBSTITUTIONS: &str = concat!(
    r"s|mirror\+file:/etc/apt/apt-mirrors\.txt|${ubuntu_archive}/|g;",
    r"s|https?://(azure\.)?archive\.ubuntu\.com/ubuntu|${ubuntu_archive}|g"
);

#[cfg(test)]
mod monorepo_tests;
mod native_qa;

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

type Result<T> = std::result::Result<T, XtaskError>;

fn main() -> ExitCode {
    match run_xtask() {
        Ok(()) | Err(XtaskError::Help) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run_xtask() -> Result<()> {
    let mut args = env::args().skip(1);
    let Some(command) = args.next() else {
        print_help();
        return Ok(());
    };

    match command.as_str() {
        "build" => build_frame_app(args.collect()),
        "bundle" => {
            let args = args.collect::<Vec<_>>();
            bundle(&args)
        }
        "ci" => ci(),
        "run" => run_frame_app(args.collect()),
        "setup-ffmpeg" => {
            let args = args.collect::<Vec<_>>();
            setup_ffmpeg(&args)
        }
        "update-manifest" => {
            let args = args.collect::<Vec<_>>();
            update_manifest(&args)
        }
        "sign-update-manifest" => {
            let args = args.collect::<Vec<_>>();
            sign_update_manifest(&args)
        }
        "flathub-sources" => {
            let args = args.collect::<Vec<_>>();
            flathub_sources(&args)
        }
        "flathub-manifest" => {
            let args = args.collect::<Vec<_>>();
            flathub_manifest(&args)
        }
        "workflows" => {
            let args = args.collect::<Vec<_>>();
            match args.as_slice() {
                [] => write_workflows(),
                [flag] if flag == "--check" => check_workflows(),
                _ => Err(XtaskError::Usage(
                    "usage: cargo xtask workflows [--check]".to_string(),
                )),
            }
        }
        "-h" | "--help" | "help" => {
            print_help();
            Ok(())
        }
        _ => Err(XtaskError::Usage(format!("unknown command `{command}`"))),
    }
}

fn print_help() {
    println!(
        "\
Usage: cargo xtask <command>

Commands:
  run               Run the native Frame app
  build             Build frame-app
  bundle macos      Build the macOS .app and .dmg package
  bundle linux      Build the Linux tarball package
  bundle linux --all Build Linux tarball, AppImage, and Flatpak test packages
  bundle windows    Build the Windows Inno Setup installer
  setup-ffmpeg      Download FFmpeg and FFprobe reference tools for tests
  update-manifest   Generate a signed-update manifest from release artifacts
  sign-update-manifest Sign update-manifest.json with FRAME_UPDATE_SIGNING_KEY
  flathub-sources   Create Flathub source and cargo-vendor release archives
  flathub-manifest  Render Flathub repository manifest files
  ci                Run local formatting, tests, lints, and script checks
  workflows         Regenerate GitHub Actions workflows
  workflows --check Verify checked-in workflows match the generator exactly
"
    );
}

fn build_media_worker(args: &[String]) -> Result<()> {
    let mut command = vec![
        "build".to_string(),
        "--package".to_string(),
        "frame-media".to_string(),
    ];
    let mut args = args.iter().take_while(|arg| arg.as_str() != "--");
    while let Some(arg) = args.next() {
        let flag = arg.split('=').next().unwrap_or(arg);
        if [
            "--release",
            "--locked",
            "--offline",
            "--frozen",
            "--target",
            "--target-dir",
            "--profile",
        ]
        .contains(&flag)
        {
            command.push(arg.clone());
            if ["--target", "--target-dir", "--profile"].contains(&arg.as_str())
                && let Some(value) = args.next()
            {
                command.push(value.clone());
            }
        }
    }
    run_command_path("cargo", &command)
}

fn run_frame_app(args: Vec<String>) -> Result<()> {
    build_media_worker(&args)?;
    let mut cargo_args = vec![
        "run".to_string(),
        "--manifest-path".to_string(),
        "frame-app/Cargo.toml".to_string(),
    ];
    cargo_args.extend(args);
    run_command_path("cargo", &cargo_args)
}

fn build_frame_app(args: Vec<String>) -> Result<()> {
    build_media_worker(&args)?;
    let mut cargo_args = vec![
        "build".to_string(),
        "--manifest-path".to_string(),
        "frame-app/Cargo.toml".to_string(),
    ];
    cargo_args.extend(args);
    run_command_path("cargo", &cargo_args)
}

fn bundle(args: &[String]) -> Result<()> {
    let Some(platform) = args.first() else {
        return Err(XtaskError::Usage(
            "missing bundle platform: expected macos, linux, or windows".to_string(),
        ));
    };
    let script_args = args.iter().skip(1).map(String::as_str).collect::<Vec<_>>();

    match platform.as_str() {
        "macos" | "mac" | "darwin" => run_script("./script/bundle-mac", &script_args),
        "linux" => run_script("./script/bundle-linux", &script_args),
        "windows" | "win" => bundle_windows(&script_args),
        other => Err(XtaskError::Usage(format!(
            "unknown bundle platform `{other}`"
        ))),
    }
}

const WINDOWS_BUNDLE_HOST_ERROR: &str = "Windows bundles must be built on Windows.";

fn bundle_windows(args: &[&str]) -> Result<()> {
    if !cfg!(target_os = "windows") {
        return Err(XtaskError::Usage(WINDOWS_BUNDLE_HOST_ERROR.to_string()));
    }
    run_script("./script/bundle-windows.ps1", args)
}

fn setup_ffmpeg(args: &[String]) -> Result<()> {
    let options = SetupFfmpegOptions::parse(args)?;
    let target = ffmpeg_target_for(
        options
            .platform
            .as_deref()
            .unwrap_or_else(|| host_platform()),
        options.arch.as_deref().unwrap_or(host_arch()),
    )?;
    let binary_dir = repo_root()?.join("frame-app/resources/binaries");

    fs::create_dir_all(&binary_dir)?;
    println!(
        "Detected {}. Preparing FFmpeg {FFMPEG_VERSION} binaries...",
        target.label()
    );

    match target {
        FfmpegTarget::Individual { binaries, .. } => {
            for entry in binaries {
                process_ffmpeg_entry(entry, &binary_dir, options.force)?;
            }
        }
        FfmpegTarget::SharedArchive {
            archive, entries, ..
        } => {
            process_ffmpeg_shared_archive(archive, entries, &binary_dir, options.force)?;
        }
    }

    println!("All binaries are ready in frame-app/resources/binaries.");
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
struct SetupFfmpegOptions {
    force: bool,
    platform: Option<String>,
    arch: Option<String>,
}

impl SetupFfmpegOptions {
    fn parse(args: &[String]) -> Result<Self> {
        let mut force = false;
        let mut platform = None;
        let mut arch = None;
        let mut index = 0;

        while index < args.len() {
            match args[index].as_str() {
                "--force" => {
                    force = true;
                    index += 1;
                }
                "--platform" => {
                    let Some(value) = args.get(index + 1) else {
                        return Err(XtaskError::Usage(
                            "missing value for --platform".to_string(),
                        ));
                    };
                    platform = Some(value.clone());
                    index += 2;
                }
                "--arch" => {
                    let Some(value) = args.get(index + 1) else {
                        return Err(XtaskError::Usage("missing value for --arch".to_string()));
                    };
                    arch = Some(value.clone());
                    index += 2;
                }
                "-h" | "--help" => {
                    println!(
                        "\
Usage: cargo xtask setup-ffmpeg [options]

Options:
  --force              Re-download binaries even when they already exist
  --platform <name>    Override platform: darwin, linux, or win32
  --arch <name>        Override architecture: x64, x86_64, arm64, or aarch64
"
                    );
                    return Err(XtaskError::Help);
                }
                other => {
                    return Err(XtaskError::Usage(format!(
                        "unknown setup-ffmpeg option `{other}`"
                    )));
                }
            }
        }

        Ok(Self {
            force,
            platform,
            arch,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct FfmpegBinaryEntry {
    id: &'static str,
    archive: Option<FfmpegArchive>,
    expected_names: &'static [&'static str],
    destination_name: &'static str,
    sha256: &'static str,
    make_executable: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FfmpegArchive {
    url: &'static str,
    sha256: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FfmpegTarget {
    Individual {
        label: &'static str,
        binaries: &'static [FfmpegBinaryEntry],
    },
    SharedArchive {
        label: &'static str,
        archive: FfmpegArchive,
        entries: &'static [FfmpegBinaryEntry],
    },
}

impl FfmpegTarget {
    const fn label(&self) -> &'static str {
        match self {
            Self::Individual { label, .. } | Self::SharedArchive { label, .. } => label,
        }
    }
}

const MACOS_X86_64_BINARIES: &[FfmpegBinaryEntry] = &[
    FfmpegBinaryEntry {
        id: "ffmpeg",
        archive: Some(FfmpegArchive {
            url: "https://ffmpeg.martin-riedl.de/download/macos/amd64/1789931006_9.0.2/ffmpeg.zip",
            sha256: "7c6b4125b191cbf773832dc51f424cf2b6bb7da43007d1e066f95909e47cacd4",
        }),
        expected_names: &["ffmpeg"],
        destination_name: "ffmpeg-x86_64-apple-darwin",
        sha256: "b25689cf2211c0582d317e849912769a1f1c93904fe102c485b5364a425633d1",
        make_executable: true,
    },
    FfmpegBinaryEntry {
        id: "ffprobe",
        archive: Some(FfmpegArchive {
            url: "https://ffmpeg.martin-riedl.de/download/macos/amd64/1789931006_9.0.2/ffprobe.zip",
            sha256: "2322438ed2f6319a691291b247d09c69dcaa3a982460d1f269a7e1af335cfdfd",
        }),
        expected_names: &["ffprobe"],
        destination_name: "ffprobe-x86_64-apple-darwin",
        sha256: "b5df9964b0c2048318fafedcd4e3bbafbc561033cee77de8da1840685d8a9d0d",
        make_executable: true,
    },
];

const MACOS_AARCH64_BINARIES: &[FfmpegBinaryEntry] = &[
    FfmpegBinaryEntry {
        id: "ffmpeg",
        archive: Some(FfmpegArchive {
            url: "https://ffmpeg.martin-riedl.de/download/macos/arm64/1789931890_9.0.2/ffmpeg.zip",
            sha256: "c8ed4c4e6978a03c485edbfe4e0a5dc2380f8a30bba5150531b31b094492d924",
        }),
        expected_names: &["ffmpeg"],
        destination_name: "ffmpeg-aarch64-apple-darwin",
        sha256: "2e11c6f90993cdb79fff84d3f90044d28316b310e75b3e030cfc9a54f2c9d384",
        make_executable: true,
    },
    FfmpegBinaryEntry {
        id: "ffprobe",
        archive: Some(FfmpegArchive {
            url: "https://ffmpeg.martin-riedl.de/download/macos/arm64/1789931890_9.0.2/ffprobe.zip",
            sha256: "fcbe839537485eaee7a7a8bc5cbc0f90d53617e80943e8a5b2e31cb851197ea6",
        }),
        expected_names: &["ffprobe"],
        destination_name: "ffprobe-aarch64-apple-darwin",
        sha256: "2738aa46a7f9acbc8ab09a6715554c90f7de603171ac403726765685df6a0059",
        make_executable: true,
    },
];

const LINUX_X86_64_BINARIES: &[FfmpegBinaryEntry] = &[
    FfmpegBinaryEntry {
        id: "ffmpeg",
        archive: Some(FfmpegArchive {
            url: "https://ffmpeg.martin-riedl.de/download/linux/amd64/1789931100_9.0.2/ffmpeg.zip",
            sha256: "fa8ecf4abbd290d98f7d188b8649cc6b391ae209a98452be955a15aab1909d7f",
        }),
        expected_names: &["ffmpeg"],
        destination_name: "ffmpeg-x86_64-unknown-linux-gnu",
        sha256: "2624cfce1acdb259fe72b6d020dac937a1e7e66cf3578d8c4d43704e69a42cba",
        make_executable: true,
    },
    FfmpegBinaryEntry {
        id: "ffprobe",
        archive: Some(FfmpegArchive {
            url: "https://ffmpeg.martin-riedl.de/download/linux/amd64/1789931100_9.0.2/ffprobe.zip",
            sha256: "3f428c49070be3d24ec338602b76d412e401ffcb8a5641ef0e729181a232fc32",
        }),
        expected_names: &["ffprobe"],
        destination_name: "ffprobe-x86_64-unknown-linux-gnu",
        sha256: "fa300ee31cd55e7a8d052f16d017fde3b68d842dff39e0c29575ced5278947d6",
        make_executable: true,
    },
];

const LINUX_AARCH64_BINARIES: &[FfmpegBinaryEntry] = &[
    FfmpegBinaryEntry {
        id: "ffmpeg",
        archive: Some(FfmpegArchive {
            url: "https://ffmpeg.martin-riedl.de/download/linux/arm64/1789931697_9.0.2/ffmpeg.zip",
            sha256: "93a76ae90db5474eecdf951a729857c64f3de23567228d6a7d5e6e8e3cd1021b",
        }),
        expected_names: &["ffmpeg"],
        destination_name: "ffmpeg-aarch64-unknown-linux-gnu",
        sha256: "d8802725e54217a3fcb22dfb14d95cb648c0383685802bb155091575cf44a3ff",
        make_executable: true,
    },
    FfmpegBinaryEntry {
        id: "ffprobe",
        archive: Some(FfmpegArchive {
            url: "https://ffmpeg.martin-riedl.de/download/linux/arm64/1789931697_9.0.2/ffprobe.zip",
            sha256: "bcbe80fb741c180083327afaf5434812e006b33cacde2016b9aeaf6936128330",
        }),
        expected_names: &["ffprobe"],
        destination_name: "ffprobe-aarch64-unknown-linux-gnu",
        sha256: "814bee3ef4bd807ec3c0baa0dd83acf6f7d399d7df4fe14218f5492211183e76",
        make_executable: true,
    },
];

// BtbN retains month-end snapshots for two years; ordinary daily builds expire after 14 days.
const WINDOWS_X86_64_ARCHIVE: FfmpegArchive = FfmpegArchive {
    url: "https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/autobuild-2026-10-31-12-59/ffmpeg-n9.0.2-39-g7adfbe40dc-win64-gpl-9.0.zip",
    sha256: "693f3e224bc184b40524a62ca47526cfebaf2504414021b92fe75f677ad868b9",
};

const WINDOWS_X86_64_BINARIES: &[FfmpegBinaryEntry] = &[
    FfmpegBinaryEntry {
        id: "ffmpeg",
        archive: None,
        expected_names: &["ffmpeg.exe"],
        destination_name: "ffmpeg-x86_64-pc-windows-msvc.exe",
        sha256: "c930b63cb1ee8b7e2eaf9c15161160edd5c9acad34f0303b5855c8eb142a7e8d",
        make_executable: false,
    },
    FfmpegBinaryEntry {
        id: "ffprobe",
        archive: None,
        expected_names: &["ffprobe.exe"],
        destination_name: "ffprobe-x86_64-pc-windows-msvc.exe",
        sha256: "075848c1bbb8b4e2e0b0ecba06e8ad06c889a8902ed219d6a9f5758c417ca108",
        make_executable: false,
    },
];

fn ffmpeg_target_for(platform: &str, arch: &str) -> Result<FfmpegTarget> {
    match (platform, arch) {
        ("darwin", "x64" | "x86_64") => {
            Ok(martin_ffmpeg_target("macOS (Intel)", MACOS_X86_64_BINARIES))
        }
        ("darwin", "arm64" | "aarch64") => Ok(martin_ffmpeg_target(
            "macOS (Apple Silicon)",
            MACOS_AARCH64_BINARIES,
        )),
        ("linux", "x64" | "x86_64" | "amd64") => {
            Ok(martin_ffmpeg_target("Linux x86_64", LINUX_X86_64_BINARIES))
        }
        ("linux", "arm64" | "aarch64") => {
            Ok(martin_ffmpeg_target("Linux ARM64", LINUX_AARCH64_BINARIES))
        }
        ("win32" | "windows", "x64" | "x86_64") => Ok(windows_ffmpeg_target()),
        _ => Err(XtaskError::Usage(format!(
            "unsupported platform or architecture: {platform}/{arch}"
        ))),
    }
}

const fn martin_ffmpeg_target(
    label: &'static str,
    binaries: &'static [FfmpegBinaryEntry],
) -> FfmpegTarget {
    FfmpegTarget::Individual { label, binaries }
}

const fn windows_ffmpeg_target() -> FfmpegTarget {
    FfmpegTarget::SharedArchive {
        label: "Windows x86_64",
        archive: WINDOWS_X86_64_ARCHIVE,
        entries: WINDOWS_X86_64_BINARIES,
    }
}

fn required_option_value(args: &[String], index: &mut usize, flag: &str) -> Result<String> {
    let Some(value) = args.get(*index + 1) else {
        return Err(XtaskError::Usage(format!("missing value for {flag}")));
    };
    if value.starts_with("--") {
        return Err(XtaskError::Usage(format!("missing value for {flag}")));
    }
    *index += 2;
    Ok(value.clone())
}

fn update_manifest(args: &[String]) -> Result<()> {
    let options = UpdateManifestOptions::parse(args)?;
    let mut assets = BTreeMap::new();

    for artifact in &options.artifacts {
        let file_name = artifact
            .path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| {
                XtaskError::Usage(format!(
                    "artifact path has no file name: {}",
                    artifact.path.display()
                ))
            })?
            .to_string();
        let metadata = fs::metadata(&artifact.path)?;
        if !metadata.is_file() {
            return Err(XtaskError::Usage(format!(
                "artifact is not a file: {}",
                artifact.path.display()
            )));
        }

        assets.insert(
            artifact.platform.as_str().to_string(),
            UpdateAsset {
                target_triple: artifact.platform.target_triple().to_string(),
                kind: artifact.kind,
                file_name: file_name.clone(),
                url: options.asset_url(&file_name),
                size_bytes: metadata.len(),
                sha256: file_sha256_hex(&artifact.path)?,
                installer_args: installer_args_for(artifact.kind),
            },
        );
    }

    let manifest = UpdateManifest {
        schema_version: 1,
        app_id: "Frame".to_string(),
        channel: options.channel,
        version: options.version,
        published_at: options.published_at,
        min_supported_version: options.min_supported_version,
        release_notes_url: options.release_notes_url.or_else(|| {
            Some(format!(
                "https://github.com/66HEX/frame/releases/tag/{}",
                options.release_tag
            ))
        }),
        release_notes_markdown: options.release_notes_markdown,
        assets,
    };
    let bytes = serde_json::to_vec_pretty(&manifest)?;
    write_atomic(&options.out, &bytes)?;
    println!("Created {}", options.out.display());

    Ok(())
}

fn sign_update_manifest(args: &[String]) -> Result<()> {
    let options = SignUpdateManifestOptions::parse(args)?;
    let signing_key = env::var("FRAME_UPDATE_SIGNING_KEY").map_err(|_| {
        XtaskError::Usage(
            "FRAME_UPDATE_SIGNING_KEY must contain the base64 Ed25519 seed".to_string(),
        )
    })?;
    let manifest_bytes = fs::read(&options.manifest)?;
    let signature = sign_manifest_bytes(&manifest_bytes, &signing_key)?;
    write_atomic(&options.out, signature.as_bytes())?;
    println!("Created {}", options.out.display());

    Ok(())
}

fn flathub_sources(args: &[String]) -> Result<()> {
    let options = FlathubSourcesOptions::parse(args)?;
    let root = repo_root()?;
    let output_dir = root.join(&options.out_dir);
    let source_archive = output_dir.join(format!("frame-{}-source.tar.gz", options.version));
    let vendor_dir = output_dir.join("cargo-vendor");
    let vendor_archive = output_dir.join(format!("frame-{}-cargo-vendor.tar.gz", options.version));
    let checksums_path = output_dir.join("checksums.env");

    fs::create_dir_all(&output_dir)?;
    if vendor_dir.exists() {
        fs::remove_dir_all(&vendor_dir)?;
    }
    for archive in [&source_archive, &vendor_archive] {
        if archive.exists() {
            fs::remove_file(archive)?;
        }
    }

    archive_flathub_source(&root, &source_archive, &options.version)?;
    let vendor_config = run_command_capture(
        "cargo",
        &[
            "vendor".to_string(),
            "--locked".to_string(),
            path_to_string_lossy(&vendor_dir),
        ],
    )?;
    let normalized_vendor_config =
        vendor_config.replace(&path_to_string_lossy(&vendor_dir), "cargo-vendor");
    fs::write(
        vendor_dir.join("cargo-config.toml"),
        normalized_vendor_config,
    )?;
    archive_flathub_vendor(&vendor_dir, &vendor_archive)?;

    let source_sha256 = file_sha256_hex(&source_archive)?;
    let vendor_sha256 = file_sha256_hex(&vendor_archive)?;
    fs::write(
        &checksums_path,
        format!(
            "FRAME_SOURCE_ARCHIVE={}\nFRAME_SOURCE_SHA256={source_sha256}\nFRAME_CARGO_VENDOR_ARCHIVE={}\nFRAME_CARGO_VENDOR_SHA256={vendor_sha256}\n",
            source_archive
                .file_name()
                .and_then(OsStr::to_str)
                .unwrap_or_default(),
            vendor_archive
                .file_name()
                .and_then(OsStr::to_str)
                .unwrap_or_default(),
        ),
    )?;

    println!("Wrote {}", source_archive.display());
    println!("Wrote {}", vendor_archive.display());
    println!("Wrote {}", checksums_path.display());
    Ok(())
}

fn archive_flathub_vendor(directory: &Path, archive: &Path) -> Result<()> {
    // bsdtar on macOS otherwise emits binary AppleDouble files next to XML
    // inputs. Linux build scripts then attempt to parse them as source files.
    let status = Command::new("tar")
        .env("COPYFILE_DISABLE", "1")
        .arg("--exclude=._*")
        .arg("-czf")
        .arg(archive)
        .arg("-C")
        .arg(directory)
        .arg(".")
        .status()?;
    if !status.success() {
        return Err(XtaskError::CommandFailed {
            program: "tar".into(),
            status,
        });
    }
    Ok(())
}

fn archive_flathub_source(root: &Path, archive: &Path, version: &str) -> Result<()> {
    // The native source distribution does not need website assets. Keep normal
    // repository archives complete by applying the exclusion only here.
    run_command_path_in(
        root,
        "git",
        &[
            "archive".to_string(),
            "--format=tar.gz".to_string(),
            format!("--prefix=frame-{version}/"),
            "-o".to_string(),
            path_to_string_lossy(archive),
            "HEAD".to_string(),
            "--".to_string(),
            ".".to_string(),
            ":(top,exclude)website".to_string(),
        ],
    )
}

fn flathub_manifest(args: &[String]) -> Result<()> {
    let options = FlathubManifestOptions::parse(args)?;
    let root = repo_root()?;
    let out_dir = root.join(&options.out);
    fs::create_dir_all(&out_dir)?;

    let manifest = render_flathub_manifest_template(
        &fs::read_to_string(root.join(FLATHUB_MANIFEST_TEMPLATE_PATH))?,
        &options,
    );
    let metainfo = fs::read_to_string(root.join(FLATHUB_METAINFO_PATH))?;
    validate_flathub_metainfo_version(&metainfo, &options.version)?;

    fs::write(out_dir.join("io.github._66HEX.Frame.yml"), manifest)?;
    fs::write(
        out_dir.join("io.github._66HEX.Frame.metainfo.xml"),
        metainfo,
    )?;
    println!("Wrote {}", out_dir.display());
    Ok(())
}

fn render_flathub_manifest_template(template: &str, options: &FlathubManifestOptions) -> String {
    template
        .replace("@@FRAME_SOURCE_URL@@", &options.source_url)
        .replace("@@FRAME_SOURCE_SHA256@@", &options.source_sha256)
        .replace("@@FRAME_CARGO_VENDOR_URL@@", &options.vendor_url)
        .replace("@@FRAME_CARGO_VENDOR_SHA256@@", &options.vendor_sha256)
}

fn validate_flathub_metainfo_version(metainfo: &str, version: &str) -> Result<()> {
    let release_prefix = format!(r#"<release version="{version}" date=""#);
    if metainfo.contains(&release_prefix) {
        return Ok(());
    }

    Err(XtaskError::Usage(format!(
        "{FLATHUB_METAINFO_PATH} does not contain release metadata for version {version}"
    )))
}

fn path_to_string_lossy(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[derive(Clone, Debug)]
struct FlathubSourcesOptions {
    version: String,
    out_dir: PathBuf,
}

impl FlathubSourcesOptions {
    fn parse(args: &[String]) -> Result<Self> {
        let mut version = None;
        let mut out_dir = PathBuf::from("target/flathub");
        let mut index = 0;

        while index < args.len() {
            match args[index].as_str() {
                "--version" => {
                    version = Some(required_option_value(args, &mut index, "--version")?);
                }
                "--out-dir" => {
                    out_dir = PathBuf::from(required_option_value(args, &mut index, "--out-dir")?);
                }
                "-h" | "--help" => {
                    println!(
                        "\
Usage: cargo xtask flathub-sources --version <semver> [--out-dir <path>]
"
                    );
                    return Err(XtaskError::Help);
                }
                other => {
                    return Err(XtaskError::Usage(format!(
                        "unknown flathub-sources option `{other}`"
                    )));
                }
            }
        }

        let version = version.ok_or_else(|| XtaskError::Usage("missing --version".to_string()))?;
        validate_semver(&version, "--version")?;
        Ok(Self { version, out_dir })
    }
}

#[derive(Clone, Debug)]
struct FlathubManifestOptions {
    version: String,
    source_url: String,
    source_sha256: String,
    vendor_url: String,
    vendor_sha256: String,
    out: PathBuf,
}

impl FlathubManifestOptions {
    fn parse(args: &[String]) -> Result<Self> {
        let mut version = None;
        let mut source_url = None;
        let mut source_sha256 = None;
        let mut vendor_url = None;
        let mut vendor_sha256 = None;
        let mut out = None;
        let mut index = 0;

        while index < args.len() {
            match args[index].as_str() {
                "--version" => {
                    version = Some(required_option_value(args, &mut index, "--version")?);
                }
                "--source-url" => {
                    source_url = Some(required_option_value(args, &mut index, "--source-url")?);
                }
                "--source-sha256" => {
                    source_sha256 =
                        Some(required_option_value(args, &mut index, "--source-sha256")?);
                }
                "--vendor-url" => {
                    vendor_url = Some(required_option_value(args, &mut index, "--vendor-url")?);
                }
                "--vendor-sha256" => {
                    vendor_sha256 =
                        Some(required_option_value(args, &mut index, "--vendor-sha256")?);
                }
                "--out" => {
                    out = Some(PathBuf::from(required_option_value(
                        args, &mut index, "--out",
                    )?));
                }
                "-h" | "--help" => {
                    println!(
                        "\
Usage: cargo xtask flathub-manifest [options]

Required:
  --version <semver>
  --source-url <url>
  --source-sha256 <sha256>
  --vendor-url <url>
  --vendor-sha256 <sha256>
  --out <path>
"
                    );
                    return Err(XtaskError::Help);
                }
                other => {
                    return Err(XtaskError::Usage(format!(
                        "unknown flathub-manifest option `{other}`"
                    )));
                }
            }
        }

        let options = Self {
            version: version.ok_or_else(|| XtaskError::Usage("missing --version".to_string()))?,
            source_url: source_url
                .ok_or_else(|| XtaskError::Usage("missing --source-url".to_string()))?,
            source_sha256: source_sha256
                .ok_or_else(|| XtaskError::Usage("missing --source-sha256".to_string()))?,
            vendor_url: vendor_url
                .ok_or_else(|| XtaskError::Usage("missing --vendor-url".to_string()))?,
            vendor_sha256: vendor_sha256
                .ok_or_else(|| XtaskError::Usage("missing --vendor-sha256".to_string()))?,
            out: out.ok_or_else(|| XtaskError::Usage("missing --out".to_string()))?,
        };
        validate_semver(&options.version, "--version")?;
        validate_sha256(&options.source_sha256, "--source-sha256")?;
        validate_sha256(&options.vendor_sha256, "--vendor-sha256")?;
        Ok(options)
    }
}

fn validate_semver(value: &str, flag: &str) -> Result<()> {
    semver::Version::parse(value)
        .map(|_| ())
        .map_err(|error| XtaskError::Usage(format!("invalid {flag} `{value}`: {error}")))
}

fn validate_sha256(value: &str, flag: &str) -> Result<()> {
    if value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        Ok(())
    } else {
        Err(XtaskError::Usage(format!(
            "{flag} must be a 64-character SHA-256 hex digest"
        )))
    }
}

#[derive(Clone, Debug, Default)]
struct UpdateManifestOptions {
    version: String,
    channel: UpdateChannel,
    release_tag: String,
    release_notes_url: Option<String>,
    release_notes_markdown: Option<String>,
    published_at: Option<String>,
    min_supported_version: Option<String>,
    base_url: Option<String>,
    artifacts: Vec<ReleaseArtifactSpec>,
    out: PathBuf,
}

impl UpdateManifestOptions {
    fn parse(args: &[String]) -> Result<Self> {
        let mut options = Self::default();
        let mut index = 0;

        while index < args.len() {
            match args[index].as_str() {
                "--version" => {
                    options.version = required_option_value(args, &mut index, "--version")?;
                }
                "--channel" => {
                    options.channel =
                        required_option_value(args, &mut index, "--channel")?.parse()?;
                }
                "--release-tag" => {
                    options.release_tag = required_option_value(args, &mut index, "--release-tag")?;
                }
                "--release-notes-url" => {
                    options.release_notes_url = Some(required_option_value(
                        args,
                        &mut index,
                        "--release-notes-url",
                    )?);
                }
                "--release-notes-markdown" => {
                    options.release_notes_markdown = Some(required_option_value(
                        args,
                        &mut index,
                        "--release-notes-markdown",
                    )?);
                }
                "--published-at" => {
                    options.published_at =
                        Some(required_option_value(args, &mut index, "--published-at")?);
                }
                "--min-supported-version" => {
                    options.min_supported_version = Some(required_option_value(
                        args,
                        &mut index,
                        "--min-supported-version",
                    )?);
                }
                "--base-url" => {
                    options.base_url = Some(required_option_value(args, &mut index, "--base-url")?);
                }
                "--artifact" => {
                    let spec = required_option_value(args, &mut index, "--artifact")?;
                    options.artifacts.push(ReleaseArtifactSpec::parse(&spec)?);
                }
                "--out" => {
                    options.out = PathBuf::from(required_option_value(args, &mut index, "--out")?);
                }
                "-h" | "--help" => {
                    println!(
                        "\
Usage: cargo xtask update-manifest [options]

Required:
  --version <semver>
  --release-tag <tag>
  --artifact <path:platformKey:assetKind>
  --out <path>

Options:
  --channel <stable>                  Defaults to stable
  --base-url <url>                    Defaults to GitHub release URL for tag
  --min-supported-version <semver>
  --release-notes-url <url>
  --release-notes-markdown <text>
  --published-at <iso8601>
"
                    );
                    return Err(XtaskError::Help);
                }
                other => {
                    return Err(XtaskError::Usage(format!(
                        "unknown update-manifest option `{other}`"
                    )));
                }
            }
        }

        if options.version.trim().is_empty() {
            return Err(XtaskError::Usage("missing --version".to_string()));
        }
        if options.release_tag.trim().is_empty() {
            return Err(XtaskError::Usage("missing --release-tag".to_string()));
        }
        if options.artifacts.is_empty() {
            return Err(XtaskError::Usage("missing --artifact".to_string()));
        }
        if options.out.as_os_str().is_empty() {
            return Err(XtaskError::Usage("missing --out".to_string()));
        }
        semver::Version::parse(&options.version).map_err(|error| {
            XtaskError::Usage(format!("invalid --version `{}`: {error}", options.version))
        })?;
        if let Some(min_supported_version) = &options.min_supported_version {
            semver::Version::parse(min_supported_version).map_err(|error| {
                XtaskError::Usage(format!(
                    "invalid --min-supported-version `{min_supported_version}`: {error}"
                ))
            })?;
        }

        Ok(options)
    }

    fn asset_url(&self, file_name: &str) -> String {
        let base_url = self.base_url.clone().unwrap_or_else(|| {
            format!(
                "https://github.com/66HEX/frame/releases/download/{}",
                self.release_tag
            )
        });
        format!("{}/{file_name}", base_url.trim_end_matches('/'))
    }
}

#[derive(Clone, Debug)]
struct ReleaseArtifactSpec {
    path: PathBuf,
    platform: PlatformAssetKey,
    kind: UpdateAssetKind,
}

impl ReleaseArtifactSpec {
    fn parse(value: &str) -> Result<Self> {
        let mut parts = value.rsplitn(3, ':');
        let kind = parts
            .next()
            .ok_or_else(|| XtaskError::Usage(format!("invalid artifact spec `{value}`")))?
            .parse::<UpdateAssetKind>()?;
        let platform = parse_platform_asset_key(
            parts
                .next()
                .ok_or_else(|| XtaskError::Usage(format!("invalid artifact spec `{value}`")))?,
        )?;
        let path = PathBuf::from(
            parts
                .next()
                .ok_or_else(|| XtaskError::Usage(format!("invalid artifact spec `{value}`")))?,
        );

        if platform.asset_kind() != kind {
            return Err(XtaskError::Usage(format!(
                "artifact kind `{kind}` does not match platform `{}`",
                platform.as_str()
            )));
        }

        Ok(Self {
            path,
            platform,
            kind,
        })
    }
}

#[derive(Clone, Debug)]
struct SignUpdateManifestOptions {
    manifest: PathBuf,
    out: PathBuf,
}

impl SignUpdateManifestOptions {
    fn parse(args: &[String]) -> Result<Self> {
        let mut manifest = None;
        let mut out = None;
        let mut index = 0;

        while index < args.len() {
            match args[index].as_str() {
                "--manifest" => {
                    manifest = Some(PathBuf::from(required_option_value(
                        args,
                        &mut index,
                        "--manifest",
                    )?));
                }
                "--out" => {
                    out = Some(PathBuf::from(required_option_value(
                        args, &mut index, "--out",
                    )?));
                }
                "-h" | "--help" => {
                    println!(
                        "\
Usage: cargo xtask sign-update-manifest --manifest <path> --out <path>

Requires FRAME_UPDATE_SIGNING_KEY to contain the base64 Ed25519 seed.
"
                    );
                    return Err(XtaskError::Help);
                }
                other => {
                    return Err(XtaskError::Usage(format!(
                        "unknown sign-update-manifest option `{other}`"
                    )));
                }
            }
        }

        Ok(Self {
            manifest: manifest
                .ok_or_else(|| XtaskError::Usage("missing --manifest".to_string()))?,
            out: out.ok_or_else(|| XtaskError::Usage("missing --out".to_string()))?,
        })
    }
}

fn parse_platform_asset_key(value: &str) -> Result<PlatformAssetKey> {
    match value {
        "macos-aarch64" => Ok(PlatformAssetKey::MacosAarch64),
        "macos-x86_64" => Ok(PlatformAssetKey::MacosX8664),
        "windows-x86_64" => Ok(PlatformAssetKey::WindowsX8664),
        "linux-x86_64" => Ok(PlatformAssetKey::LinuxX8664),
        "linux-aarch64" => Ok(PlatformAssetKey::LinuxAarch64),
        other => Err(XtaskError::Usage(format!(
            "unsupported platform asset key `{other}`"
        ))),
    }
}

fn installer_args_for(kind: UpdateAssetKind) -> Vec<String> {
    match kind {
        UpdateAssetKind::WindowsInno => vec![
            "/SP-".to_string(),
            "/VERYSILENT".to_string(),
            "/SUPPRESSMSGBOXES".to_string(),
            "/NORESTART".to_string(),
        ],
        UpdateAssetKind::MacosAppZip | UpdateAssetKind::LinuxManagedTar => Vec::new(),
    }
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temp_path = path.with_extension("tmp");
    fs::write(&temp_path, bytes)?;
    match fs::rename(&temp_path, path) {
        Ok(()) => Ok(()),
        Err(_) if path.exists() => {
            fs::remove_file(path)?;
            fs::rename(&temp_path, path)?;
            Ok(())
        }
        Err(error) => Err(error.into()),
    }
}

fn process_ffmpeg_entry(entry: &FfmpegBinaryEntry, binary_dir: &Path, force: bool) -> Result<()> {
    let destination = binary_dir.join(entry.destination_name);
    if !ffmpeg_binary_needs_download(entry, &destination, force)? {
        return Ok(());
    }

    let Some(archive) = entry.archive else {
        return Err(XtaskError::Usage(format!(
            "missing download URL for {}",
            entry.id
        )));
    };

    println!("Downloading {} from {}...", entry.id, archive.url);
    let archive_bytes = download_file(archive.url)?;
    verify_bytes_sha256(&archive_bytes, archive.sha256, archive.url)?;
    extract_expected_file(&archive_bytes, entry, &destination)
}

fn process_ffmpeg_shared_archive(
    archive: FfmpegArchive,
    entries: &[FfmpegBinaryEntry],
    binary_dir: &Path,
    force: bool,
) -> Result<()> {
    let destinations = entries
        .iter()
        .map(|entry| binary_dir.join(entry.destination_name))
        .collect::<Vec<_>>();
    let needs_download = entries
        .iter()
        .zip(&destinations)
        .map(|(entry, destination)| ffmpeg_binary_needs_download(entry, destination, force))
        .collect::<Result<Vec<_>>>()?;

    if !needs_download.iter().any(|needs_download| *needs_download) {
        return Ok(());
    }

    println!("Downloading Windows bundle from {}...", archive.url);
    let archive_bytes = download_file(archive.url)?;
    verify_bytes_sha256(&archive_bytes, archive.sha256, archive.url)?;

    for ((entry, destination), needs_download) in
        entries.iter().zip(&destinations).zip(needs_download)
    {
        if !needs_download {
            continue;
        }
        extract_expected_file(&archive_bytes, entry, destination)?;
    }

    Ok(())
}

fn ffmpeg_binary_needs_download(
    entry: &FfmpegBinaryEntry,
    destination: &Path,
    force: bool,
) -> Result<bool> {
    if force || !destination.is_file() {
        return Ok(true);
    }

    let actual = file_sha256_hex(destination)?;
    if actual == entry.sha256 {
        if entry.make_executable {
            make_file_executable(destination)?;
        }
        println!("Verified cached {} (SHA-256).", entry.destination_name);
        Ok(false)
    } else {
        println!(
            "Cached {} has an unexpected SHA-256; downloading it again.",
            entry.destination_name
        );
        Ok(true)
    }
}

fn download_file(url: &str) -> Result<Vec<u8>> {
    let response = ureq::get(url)
        .call()
        .map_err(|source| XtaskError::Download {
            url: url.to_string(),
            source: Box::new(source),
        })?;
    let mut bytes = Vec::new();
    response.into_body().into_reader().read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn verify_bytes_sha256(bytes: &[u8], expected: &str, subject: &str) -> Result<()> {
    let actual = format!("{:x}", Sha256::digest(bytes));
    verify_sha256(&actual, expected, subject)
}

fn verify_file_sha256(path: &Path, expected: &str) -> Result<()> {
    let actual = file_sha256_hex(path)?;
    verify_sha256(&actual, expected, &path.display().to_string())
}

fn verify_sha256(actual: &str, expected: &str, subject: &str) -> Result<()> {
    if actual == expected {
        Ok(())
    } else {
        Err(XtaskError::HashMismatch {
            subject: subject.to_string(),
            expected: expected.to_string(),
            actual: actual.to_string(),
        })
    }
}

fn extract_expected_file(
    archive_bytes: &[u8],
    entry: &FfmpegBinaryEntry,
    destination: &Path,
) -> Result<()> {
    let reader = Cursor::new(archive_bytes);
    let mut archive = zip::ZipArchive::new(reader)?;

    for index in 0..archive.len() {
        let mut file = archive.by_index(index)?;
        if file.is_file() && archive_entry_name_matches(file.name()?.as_ref(), entry.expected_names)
        {
            write_archive_file(&mut file, destination, entry.sha256, entry.make_executable)?;
            println!("Placed {}.", entry.destination_name);
            return Ok(());
        }
    }

    Err(XtaskError::ArchiveEntryMissing {
        expected_names: entry.expected_names.join(", "),
    })
}

fn archive_entry_name_matches(name: &str, expected_names: &[&str]) -> bool {
    let file_name = name.rsplit(['/', '\\']).next().unwrap_or(name);
    expected_names.contains(&file_name)
}

fn write_archive_file(
    reader: &mut impl Read,
    destination: &Path,
    expected_sha256: &str,
    make_executable: bool,
) -> Result<()> {
    let Some(file_name) = destination.file_name().and_then(|name| name.to_str()) else {
        return Err(XtaskError::Usage(format!(
            "invalid destination path `{}`",
            destination.display()
        )));
    };

    let temporary_destination = destination.with_file_name(format!(".{file_name}.download"));
    {
        let mut output = fs::File::create(&temporary_destination)?;
        io::copy(reader, &mut output)?;
    }

    if let Err(error) = verify_file_sha256(&temporary_destination, expected_sha256) {
        let _ = fs::remove_file(&temporary_destination);
        return Err(error);
    }

    if make_executable {
        make_file_executable(&temporary_destination)?;
    }

    if destination.exists() {
        fs::remove_file(destination)?;
    }
    fs::rename(temporary_destination, destination)?;
    Ok(())
}

#[cfg(unix)]
fn make_file_executable(path: &Path) -> Result<()> {
    let mut permissions = fs::metadata(path)?.permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(path, permissions)?;
    Ok(())
}

#[cfg(not(unix))]
fn make_file_executable(_path: &Path) -> Result<()> {
    Ok(())
}

fn host_platform() -> &'static str {
    match env::consts::OS {
        "macos" => "darwin",
        "windows" => "win32",
        other => other,
    }
}

const fn host_arch() -> &'static str {
    env::consts::ARCH
}

fn ci() -> Result<()> {
    check_theme_color_literals()?;
    run_command("bash", &["-n", "script/bundle-mac"])?;
    run_command("bash", &["-n", "script/bundle-linux"])?;
    check_workflows()?;
    run_command("git", &["diff", "--check"])?;
    run_command("cargo", &["fmt", "--all", "--", "--check"])?;
    run_command(
        "cargo",
        &[
            "clippy",
            "--workspace",
            "--all-targets",
            "--locked",
            "--",
            "-D",
            "warnings",
        ],
    )?;
    run_command("cargo", &["test", "--workspace", "--locked"])?;
    Ok(())
}

const LEGACY_THEME_TOKENS: [&str; 12] = [
    "BACKGROUND",
    "FOREGROUND",
    "TRANSPARENT",
    "SIDEBAR",
    "DROPDOWN",
    "FRAME_GRAY_100",
    "FRAME_GRAY_200",
    "FRAME_GRAY_400",
    "FRAME_GRAY_600",
    "FRAME_BLUE",
    "FRAME_RED",
    "FRAME_AMBER",
];

struct ApprovedUiColorLiteral {
    path: &'static str,
    function: &'static str,
    constructor: &'static str,
    arguments: &'static [f64],
}

const APPROVED_UI_COLOR_LITERALS: [ApprovedUiColorLiteral; 5] = [
    ApprovedUiColorLiteral {
        path: "frame-app/src/app/components/color_picker.rs",
        function: "frame_color_picker_sv_canvas",
        constructor: "hsla",
        arguments: &[0.0, 0.0, 1.0, 1.0],
    },
    ApprovedUiColorLiteral {
        path: "frame-app/src/app/components/color_picker.rs",
        function: "frame_color_picker_sv_canvas",
        constructor: "hsla",
        arguments: &[0.0, 0.0, 1.0, 0.0],
    },
    ApprovedUiColorLiteral {
        path: "frame-app/src/app/components/color_picker.rs",
        function: "frame_color_picker_sv_canvas",
        constructor: "hsla",
        arguments: &[0.0, 0.0, 0.0, 1.0],
    },
    ApprovedUiColorLiteral {
        path: "frame-app/src/app/components/color_picker.rs",
        function: "frame_color_picker_sv_canvas",
        constructor: "hsla",
        arguments: &[0.0, 0.0, 0.0, 0.0],
    },
    ApprovedUiColorLiteral {
        path: "frame-app/src/app/preview/crop_overlay.rs",
        function: "crop_mask_rect",
        constructor: "hsla",
        arguments: &[0.0, 0.0, 0.0, 0.55],
    },
];

#[derive(Debug, PartialEq)]
struct UiColorLiteralCall {
    function: Option<String>,
    constructor: &'static str,
    arguments: Vec<f64>,
}

#[derive(Debug, Default, PartialEq)]
struct ThemeColorAudit {
    legacy_tokens: BTreeSet<String>,
    color_literals: Vec<UiColorLiteralCall>,
}

#[derive(Default)]
struct ThemeColorVisitor {
    current_function: Option<String>,
    audit: ThemeColorAudit,
}

impl<'ast> Visit<'ast> for ThemeColorVisitor {
    fn visit_ident(&mut self, ident: &'ast syn::Ident) {
        let identifier = ident.to_string();
        if LEGACY_THEME_TOKENS.contains(&identifier.as_str()) {
            self.audit.legacy_tokens.insert(identifier);
        }
    }

    fn visit_item_fn(&mut self, function: &'ast ItemFn) {
        let previous = self
            .current_function
            .replace(function.sig.ident.to_string());
        visit::visit_item_fn(self, function);
        self.current_function = previous;
    }

    fn visit_impl_item_fn(&mut self, function: &'ast ImplItemFn) {
        let previous = self
            .current_function
            .replace(function.sig.ident.to_string());
        visit::visit_impl_item_fn(self, function);
        self.current_function = previous;
    }

    fn visit_expr_call(&mut self, call: &'ast syn::ExprCall) {
        if let Some((constructor, arguments)) = numeric_color_literal(call) {
            self.audit.color_literals.push(UiColorLiteralCall {
                function: self.current_function.clone(),
                constructor,
                arguments,
            });
        }
        visit::visit_expr_call(self, call);
    }
}

fn numeric_color_literal(call: &syn::ExprCall) -> Option<(&'static str, Vec<f64>)> {
    let constructor = audited_color_constructor(&call.func)?;
    let arguments = call
        .args
        .iter()
        .map(numeric_literal_value)
        .collect::<Option<Vec<_>>>()?;
    (!arguments.is_empty()).then_some((constructor, arguments))
}

fn audited_color_constructor(callee: &Expr) -> Option<&'static str> {
    let Expr::Path(path) = callee else {
        return None;
    };
    let last = path.path.segments.last()?.ident.to_string();
    match last.as_str() {
        "rgb" => Some("rgb"),
        "rgba" => Some("rgba"),
        "hsla" => Some("hsla"),
        "from_rgb"
            if path
                .path
                .segments
                .iter()
                .rev()
                .nth(1)
                .is_some_and(|segment| segment.ident == "RgbaToken") =>
        {
            Some("RgbaToken::from_rgb")
        }
        "new"
            if path
                .path
                .segments
                .iter()
                .rev()
                .nth(1)
                .is_some_and(|segment| segment.ident == "OklchToken") =>
        {
            Some("OklchToken::new")
        }
        _ => None,
    }
}

fn numeric_literal_value(expression: &Expr) -> Option<f64> {
    match expression {
        Expr::Lit(literal) => match &literal.lit {
            Lit::Int(value) => value.base10_digits().parse().ok(),
            Lit::Float(value) => value.base10_digits().parse().ok(),
            _ => None,
        },
        Expr::Unary(unary) if matches!(&unary.op, UnOp::Neg(_)) => {
            numeric_literal_value(&unary.expr).map(|value| -value)
        }
        Expr::Group(group) => numeric_literal_value(&group.expr),
        Expr::Paren(parenthesized) => numeric_literal_value(&parenthesized.expr),
        _ => None,
    }
}

fn analyze_theme_color_source(source: &str) -> syn::Result<ThemeColorAudit> {
    let file = syn::parse_file(source)?;
    let mut visitor = ThemeColorVisitor::default();
    visitor.visit_file(&file);
    Ok(visitor.audit)
}

fn approved_ui_color_literal_index(path: &str, literal: &UiColorLiteralCall) -> Option<usize> {
    APPROVED_UI_COLOR_LITERALS.iter().position(|approved| {
        approved.path == path
            && literal.function.as_deref() == Some(approved.function)
            && literal.constructor == approved.constructor
            && literal.arguments == approved.arguments
    })
}

fn check_theme_color_literals() -> Result<()> {
    let root = repo_root()?;
    let mut source_paths = Vec::new();
    collect_rust_sources(&root.join("frame-app/src"), &mut source_paths)?;
    source_paths.sort();

    let mut approved_counts = vec![0_usize; APPROVED_UI_COLOR_LITERALS.len()];
    let mut violations = Vec::new();

    for path in source_paths {
        let source = fs::read_to_string(&path)?;
        let relative_path = path
            .strip_prefix(&root)
            .expect("theme audit sources should live inside the repository")
            .to_string_lossy()
            .replace('\\', "/");
        let audit = match analyze_theme_color_source(&source) {
            Ok(audit) => audit,
            Err(error) => {
                violations.push(format!(
                    "{relative_path}: failed to parse Rust source: {error}"
                ));
                continue;
            }
        };

        for token in audit.legacy_tokens {
            violations.push(format!("{relative_path}: legacy theme token `{token}`"));
        }

        if !relative_path.starts_with("frame-app/src/app/") {
            continue;
        }
        for literal in audit.color_literals {
            if let Some(index) = approved_ui_color_literal_index(&relative_path, &literal) {
                approved_counts[index] += 1;
            } else {
                let function = literal.function.as_deref().unwrap_or("<module>");
                let arguments = literal
                    .arguments
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(", ");
                violations.push(format!(
                    "{relative_path}: unapproved {}({arguments}) in `{function}`",
                    literal.constructor
                ));
            }
        }
    }

    for (approved, actual_count) in APPROVED_UI_COLOR_LITERALS.iter().zip(approved_counts) {
        if actual_count != 1 {
            violations.push(format!(
                "{}: expected one approved {} literal in `{}`, found {actual_count}",
                approved.path, approved.constructor, approved.function
            ));
        }
    }

    if violations.is_empty() {
        println!("Theme color audit passed: no legacy tokens or unapproved UI literals.");
        Ok(())
    } else {
        Err(XtaskError::ThemeColorAudit {
            details: violations.join("\n"),
        })
    }
}

fn collect_rust_sources(directory: &Path, paths: &mut Vec<PathBuf>) -> Result<()> {
    for entry in fs::read_dir(directory)? {
        let path = entry?.path();
        if path.is_dir() {
            collect_rust_sources(&path, paths)?;
        } else if path.extension().and_then(OsStr::to_str) == Some("rs") {
            paths.push(path);
        }
    }
    Ok(())
}

fn write_workflows() -> Result<()> {
    let root = repo_root()?;
    for (relative_path, content) in generated_workflows() {
        let path = root.join(relative_path);
        fs::create_dir_all(path.parent().expect("workflow path should have a parent"))?;
        fs::write(&path, content)?;
        println!("Wrote {}", path.display());
    }
    Ok(())
}

fn check_workflows() -> Result<()> {
    let root = repo_root()?;
    for (relative_path, expected) in generated_workflows() {
        let path = root.join(relative_path);
        let actual = fs::read_to_string(&path).map_err(|error| {
            XtaskError::Usage(format!(
                "failed to read generated workflow `{}`: {error}",
                path.display()
            ))
        })?;
        if actual != expected {
            return Err(XtaskError::GeneratedWorkflowOutOfDate {
                path: relative_path.to_string(),
            });
        }
    }
    println!("Checked-in GitHub Actions workflows match the xtask generator.");
    Ok(())
}

fn generated_workflows() -> Vec<(&'static str, String)> {
    vec![
        (CI_WORKFLOW_PATH, ci_workflow()),
        (HEVC_COMPARISON_WORKFLOW_PATH, hevc_comparison_workflow()),
        (WEBSITE_WORKFLOW_PATH, website_workflow()),
        (
            DEPENDENCY_REVIEW_WORKFLOW_PATH,
            dependency_review_workflow(),
        ),
        (CODEQL_WORKFLOW_PATH, codeql_workflow()),
        (RUN_BUNDLING_WORKFLOW_PATH, run_bundling_workflow()),
        (
            ".github/workflows/native-qa.yml",
            render_workflow(&native_qa::workflow()),
        ),
        (RELEASE_WORKFLOW_PATH, release_workflow()),
        (PUBLISH_NIXPKGS_WORKFLOW_PATH, publish_nixpkgs_workflow()),
    ]
}

fn run_script(script: &str, args: &[&str]) -> Result<()> {
    let is_powershell_script = Path::new(script)
        .extension()
        .and_then(OsStr::to_str)
        .is_some_and(|extension| extension.eq_ignore_ascii_case("ps1"));

    if is_powershell_script && !cfg!(target_os = "windows") {
        return Err(XtaskError::Usage(WINDOWS_BUNDLE_HOST_ERROR.to_string()));
    }

    if cfg!(target_os = "windows") && is_powershell_script {
        let mut command_args = vec!["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", script];
        command_args.extend_from_slice(args);
        run_command("powershell.exe", &command_args)
    } else {
        let mut command_args = Vec::with_capacity(args.len() + 1);
        command_args.push(script);
        command_args.extend_from_slice(args);
        run_command("bash", &command_args)
    }
}

fn run_command(program: &str, args: &[&str]) -> Result<()> {
    let root = repo_root()?;
    println!("$ {} {}", program, args.join(" "));
    let mut command = Command::new(program);
    command
        .args(args)
        .current_dir(root)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit());
    scrub_cargo_run_env(&mut command);
    let status = command
        .status()
        .map_err(|source| XtaskError::CommandSpawn {
            program: program.to_string(),
            source,
        })?;

    if status.success() {
        Ok(())
    } else {
        Err(XtaskError::CommandFailed {
            program: program.to_string(),
            status,
        })
    }
}

fn is_cargo_run_env(key: &str) -> bool {
    key == "CARGO_MANIFEST_DIR" || key == "CARGO_MANIFEST_PATH" || key.starts_with("CARGO_PKG_")
}

fn scrub_cargo_run_env(command: &mut Command) {
    // `cargo run` injects package variables such as CARGO_MANIFEST_DIR into the
    // running xtask. Nested cargo builds then fingerprint them differently from
    // plain-shell builds (ring hashes CARGO_MANIFEST_DIR), which rebuilds the TLS
    // stack and tries to relink the running xtask.exe. Drop them before spawning.
    for (key, _) in env::vars_os() {
        let key = key.to_string_lossy();
        if is_cargo_run_env(&key) {
            command.env_remove(key.as_ref());
        }
    }
}

fn run_command_path(program: impl AsRef<OsStr>, args: &[String]) -> Result<()> {
    run_command_path_in(&repo_root()?, program, args)
}

fn run_command_path_in(root: &Path, program: impl AsRef<OsStr>, args: &[String]) -> Result<()> {
    let program = program.as_ref();
    println!(
        "$ {} {}",
        program.to_string_lossy(),
        args.iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(" ")
    );
    let status = Command::new(program)
        .args(args)
        .current_dir(root)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()
        .map_err(|source| XtaskError::CommandSpawn {
            program: program.to_string_lossy().into_owned(),
            source,
        })?;

    if status.success() {
        Ok(())
    } else {
        Err(XtaskError::CommandFailed {
            program: program.to_string_lossy().into_owned(),
            status,
        })
    }
}

fn run_command_capture(program: &str, args: &[String]) -> Result<String> {
    println!("$ {} {}", program, args.join(" "));
    let output = Command::new(program)
        .args(args)
        .current_dir(repo_root()?)
        .output()
        .map_err(|source| XtaskError::CommandSpawn {
            program: program.to_string(),
            source,
        })?;

    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        eprint!("{}", String::from_utf8_lossy(&output.stdout));
        eprint!("{}", String::from_utf8_lossy(&output.stderr));
        Err(XtaskError::CommandFailed {
            program: program.to_string(),
            status: output.status,
        })
    }
}

fn ffmpeg_cache_digest() -> String {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let mut mix = |bytes: &[u8]| {
        for &byte in bytes {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
        hash ^= 0xff;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    };
    mix(FFMPEG_VERSION.as_bytes());
    mix(WINDOWS_X86_64_ARCHIVE.sha256.as_bytes());
    for entry in MACOS_X86_64_BINARIES
        .iter()
        .chain(MACOS_AARCH64_BINARIES)
        .chain(LINUX_X86_64_BINARIES)
        .chain(LINUX_AARCH64_BINARIES)
        .chain(WINDOWS_X86_64_BINARIES)
    {
        mix(entry.destination_name.as_bytes());
        mix(entry.sha256.as_bytes());
    }
    format!("{hash:016x}")
}

fn add_step_condition(steps: &str, condition: &str) -> String {
    let lines: Vec<&str> = steps.lines().collect();
    let mut out = String::with_capacity(steps.len() + 256);
    let mut index = 0;

    while index < lines.len() {
        let line = lines[index];
        if line.starts_with("    - name: ") {
            out.push_str(line);
            out.push('\n');
            let step_end = lines[index + 1..]
                .iter()
                .position(|candidate| candidate.starts_with("    - name: "))
                .map_or(lines.len(), |offset| index + 1 + offset);
            let has_if = lines[index + 1..step_end]
                .iter()
                .any(|candidate| candidate.starts_with("      if: "));
            let mut inserted = has_if;
            let mut cursor = index + 1;
            if !inserted && cursor < step_end && lines[cursor].starts_with("      id: ") {
                out.push_str(lines[cursor]);
                out.push('\n');
                let _ = writeln!(out, "      if: {condition}");
                inserted = true;
                cursor += 1;
            } else if !inserted {
                let _ = writeln!(out, "      if: {condition}");
                inserted = true;
            }
            while cursor < step_end {
                if let Some(existing) = lines[cursor].strip_prefix("      if: ") {
                    let _ = writeln!(out, "      if: ({condition}) && ({existing})");
                } else {
                    out.push_str(lines[cursor]);
                    out.push('\n');
                }
                cursor += 1;
            }
            let _ = inserted;
            index = step_end;
            continue;
        }
        out.push_str(line);
        out.push('\n');
        index += 1;
    }

    if !steps.ends_with('\n') && out.ends_with('\n') {
        out.pop();
    }
    out
}

fn render_workflow(template: &str) -> String {
    let ffmpeg_cache_digest = ffmpeg_cache_digest();
    let replacements = [
        ("__RESTORE_MEDIA_SDK_CACHE__", RESTORE_MEDIA_SDK_CACHE),
        ("__SAVE_MEDIA_SDK_CACHE__", SAVE_MEDIA_SDK_CACHE),
        ("__FFMPEG_CACHE_STEPS__", FFMPEG_CACHE_STEPS),
        ("__FFMPEG_VERSION__", FFMPEG_VERSION),
        ("__FFMPEG_CACHE_DIGEST__", ffmpeg_cache_digest.as_str()),
        ("__RUST_VERSION__", RUST_VERSION),
        ("__CARGO_BUNDLE_VERSION__", CARGO_BUNDLE_VERSION),
        ("__CARGO_DENY_VERSION__", CARGO_DENY_VERSION),
        (
            "__CARGO_DENY_LINUX_X86_64_SHA256__",
            CARGO_DENY_LINUX_X86_64_SHA256,
        ),
        ("__CARGO_AUDIT_VERSION__", CARGO_AUDIT_VERSION),
        (
            "__CARGO_AUDIT_LINUX_X86_64_SHA256__",
            CARGO_AUDIT_LINUX_X86_64_SHA256,
        ),
        ("__CARGO_CYCLONEDX_VERSION__", CARGO_CYCLONEDX_VERSION),
        (
            "__CARGO_CYCLONEDX_LINUX_X86_64_SHA256__",
            CARGO_CYCLONEDX_LINUX_X86_64_SHA256,
        ),
        ("__INNO_SETUP_VERSION__", INNO_SETUP_VERSION),
        ("__NIX_VERSION__", NIX_VERSION),
        ("__APPIMAGETOOL_VERSION__", APPIMAGETOOL_VERSION),
        ("__APPIMAGETOOL_X86_64_SHA256__", APPIMAGETOOL_X86_64_SHA256),
        (
            "__APPIMAGETOOL_AARCH64_SHA256__",
            APPIMAGETOOL_AARCH64_SHA256,
        ),
        (
            "__TAURI_BRIDGE_LATEST_JSON_SHA256__",
            TAURI_BRIDGE_LATEST_JSON_SHA256,
        ),
        ("__KOMAC_VERSION__", KOMAC_VERSION),
        ("__KOMAC_LINUX_X86_64_SHA256__", KOMAC_LINUX_X86_64_SHA256),
        ("__ACTIONLINT_VERSION__", ACTIONLINT_VERSION),
        (
            "__ACTIONLINT_LINUX_X86_64_SHA256__",
            ACTIONLINT_LINUX_X86_64_SHA256,
        ),
    ];
    let mut workflow = template.to_string();
    for (placeholder, value) in replacements {
        workflow = workflow.replace(placeholder, value);
    }

    pin_workflow_tools(&mut workflow);
    pin_workflow_actions(&mut workflow);
    disable_checkout_credentials(&workflow)
}

fn pin_workflow_tools(workflow: &mut String) {
    let rust_install = format!(
        "      run: rustup toolchain install {RUST_VERSION} --profile minimal --component clippy,rustfmt"
    );
    *workflow = workflow.replace("      uses: dtolnay/rust-toolchain@stable", &rust_install);
    *workflow = workflow.replace(
        &rust_install,
        &format!(
            "      shell: bash\n      run: |\n        rustup toolchain install {RUST_VERSION} --profile minimal --component clippy,rustfmt\n        rustup default {RUST_VERSION}\n        test \"$(rustc --version | awk '{{print $2}}')\" = \"{RUST_VERSION}\""
        ),
    );
    *workflow = workflow.replace(
        "cargo install cargo-bundle --locked",
        &format!("cargo install cargo-bundle --version {CARGO_BUNDLE_VERSION} --locked"),
    );
    *workflow = workflow.replace(
        "choco install innosetup --no-progress -y",
        &format!("choco install innosetup --version {INNO_SETUP_VERSION} --no-progress --yes"),
    );
}

fn pin_workflow_actions(workflow: &mut String) {
    let action_replacements = [
        (
            "actions/cache/restore@v6.1.0",
            format!("actions/cache/restore@{ACTION_CACHE_SHA} # v6.1.0"),
        ),
        (
            "actions/cache/save@v6.1.0",
            format!("actions/cache/save@{ACTION_CACHE_SHA} # v6.1.0"),
        ),
        (
            "actions/checkout@v4",
            format!("actions/checkout@{ACTION_CHECKOUT_SHA} # v7.0.1"),
        ),
        (
            "actions/checkout@v7.0.0",
            format!("actions/checkout@{ACTION_CHECKOUT_SHA} # v7.0.1"),
        ),
        (
            "actions/upload-artifact@v4",
            format!("actions/upload-artifact@{ACTION_UPLOAD_ARTIFACT_SHA} # v7.0.2"),
        ),
        (
            "actions/upload-artifact@v7.0.1",
            format!("actions/upload-artifact@{ACTION_UPLOAD_ARTIFACT_SHA} # v7.0.2"),
        ),
        (
            "actions/download-artifact@v4",
            format!("actions/download-artifact@{ACTION_DOWNLOAD_ARTIFACT_SHA} # v8.0.2"),
        ),
        (
            "actions/download-artifact@v8.0.1",
            format!("actions/download-artifact@{ACTION_DOWNLOAD_ARTIFACT_SHA} # v8.0.2"),
        ),
        (
            "actions/dependency-review-action@v5.0.0",
            format!("actions/dependency-review-action@{ACTION_DEPENDENCY_REVIEW_SHA} # v5.0.1"),
        ),
        (
            "actions/attest-build-provenance@v4.1.1",
            format!(
                "actions/attest-build-provenance@{ACTION_ATTEST_BUILD_PROVENANCE_SHA} # v4.2.2"
            ),
        ),
        (
            "cachix/install-nix-action@v31.11.0",
            format!("cachix/install-nix-action@{ACTION_INSTALL_NIX_SHA} # v31.11.5"),
        ),
        (
            "cachix/install-nix-action@v31",
            format!("cachix/install-nix-action@{ACTION_INSTALL_NIX_SHA} # v31.11.5"),
        ),
        (
            "github/codeql-action/init@v4.37.1",
            format!("github/codeql-action/init@{ACTION_CODEQL_SHA} # v4.39.3"),
        ),
        (
            "github/codeql-action/analyze@v4.37.1",
            format!("github/codeql-action/analyze@{ACTION_CODEQL_SHA} # v4.39.3"),
        ),
        (
            "actions/setup-node@v7.1.0",
            format!("actions/setup-node@{ACTION_SETUP_NODE_SHA} # v7.1.0"),
        ),
    ];
    for (reference, pinned) in action_replacements {
        *workflow = workflow.replace(reference, &pinned);
    }
}

fn disable_checkout_credentials(workflow: &str) -> String {
    let lines = workflow.lines().collect::<Vec<_>>();
    let mut rendered = String::with_capacity(workflow.len() + 256);
    let mut index = 0;

    while index < lines.len() {
        let line = lines[index];
        rendered.push_str(line);
        rendered.push('\n');

        if line.trim_start().starts_with("uses: actions/checkout@") {
            let step_indent = line.len() - line.trim_start().len();
            if lines
                .get(index + 1)
                .is_some_and(|next| next.trim() == "with:")
            {
                let with_line = lines[index + 1];
                rendered.push_str(with_line);
                rendered.push('\n');
                let with_indent = with_line.len() - with_line.trim_start().len();
                let has_setting = lines[index + 2..]
                    .iter()
                    .take_while(|candidate| {
                        let trimmed = candidate.trim();
                        trimmed.is_empty()
                            || candidate.len() - candidate.trim_start().len() > with_indent
                    })
                    .any(|candidate| candidate.trim_start().starts_with("persist-credentials:"));
                if !has_setting {
                    rendered.push_str(&" ".repeat(with_indent + 2));
                    rendered.push_str("persist-credentials: false\n");
                }
                index += 2;
                continue;
            }

            rendered.push_str(&" ".repeat(step_indent));
            rendered.push_str("with:\n");
            rendered.push_str(&" ".repeat(step_indent + 2));
            rendered.push_str("persist-credentials: false\n");
        }
        index += 1;
    }

    rendered
}

fn linux_ci_setup_step() -> String {
    // GitHub's Ubuntu images use a mirror+file URI in either .list or deb822
    // sources. Keep Ubuntu's signing keys when its archive DNS needs a fallback.
    r#"    - name: steps::setup_linux
      run: |
__UBUNTU_ARCHIVE_SELECTION__
        echo "Using Ubuntu archive: $ubuntu_archive"
        sudo find /etc/apt -maxdepth 2 -type f \( -name '*.list' -o -name '*.sources' \) -exec sed -E -i "__UBUNTU_ARCHIVE_SUBSTITUTIONS__" {} +
        sudo apt-get update
        sudo apt-get install -y clang desktop-file-utils libasound2-dev libdrm-dev libfontconfig1-dev libfreetype6-dev libx11-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev pkg-config"#
        .replace("__UBUNTU_ARCHIVE_SELECTION__", UBUNTU_ARCHIVE_SELECTION)
        .replace("__UBUNTU_ARCHIVE_SUBSTITUTIONS__", UBUNTU_ARCHIVE_SUBSTITUTIONS)
}

const CI_WORKFLOW_TEMPLATE: &str = r"# Generated from xtask::workflows::ci
# Rebuild with `cargo xtask workflows`.
name: ci
on:
  workflow_dispatch:
    inputs:
      native_media_runner:
        description: Run full CI or only the native media tests on one runner
        type: choice
        default: full
        options:
          - full
          - ubuntu-22.04
          - ubuntu-22.04-arm
          - macos-15
          - macos-26-intel
          - windows-2022
  pull_request:
  push:
    branches:
      - master
permissions:
  contents: read
env:
  CARGO_INCREMENTAL: 0
concurrency:
  group: ci-${{ inputs.native_media_runner && inputs.native_media_runner != 'full' && inputs.native_media_runner || github.workflow }}-${{ github.event.pull_request.number || github.ref }}
  cancel-in-progress: true
jobs:
  changes:
    if: (inputs.native_media_runner || 'full') == 'full'
    name: changes
    runs-on: ubuntu-22.04
    outputs:
      native: ${{ steps.detect.outputs.native }}
      workflows: ${{ steps.detect.outputs.workflows }}
    steps:
    - name: steps::checkout_repo
      uses: actions/checkout@v7.0.0
      with:
        fetch-depth: 2
        persist-credentials: false
    - name: ci::detect_changes
      id: detect
      env:
        CI_BEFORE_SHA: ${{ github.event.before }}
      run: python3 script/ci-changes.py --github-output
    timeout-minutes: 5
  cargo_xtask_ci:
    needs: changes
    if: (inputs.native_media_runner || 'full') == 'full'
    name: cargo xtask ci
    runs-on: ubuntu-22.04
    steps:
    - name: ci::skip_native_notice
      if: needs.changes.outputs.native != 'true' && needs.changes.outputs.workflows != 'true'
      run: echo 'Skipping native Rust and media checks (no native/workflow changes).'
__CI_XTASK_STEPS__
    timeout-minutes: 150
  cargo_check_macos:
    needs: changes
    if: (inputs.native_media_runner || 'full') == 'full' && needs.changes.outputs.native == 'true'
    name: cargo check macos
    runs-on: macos-15
    steps:
__CI_MACOS_STEPS__
__CI_MAC_CRASH_REPORTS__
    timeout-minutes: 150
  cargo_check_windows:
    needs: changes
    if: (inputs.native_media_runner || 'full') == 'full'
    name: cargo check windows
    runs-on: windows-2022
    steps:
    - name: ci::skip_native_notice
      if: needs.changes.outputs.native != 'true'
      shell: pwsh
      run: Write-Output 'Skipping Windows native checks (no native code changes).'
__CI_WINDOWS_STEPS__
    timeout-minutes: 150
  media_other_architectures:
    needs: changes
    if: (inputs.native_media_runner || 'full') == 'full' && needs.changes.outputs.native == 'true'
    strategy:
      fail-fast: false
      matrix:
        os: [ubuntu-22.04-arm, macos-26-intel]
    runs-on: ${{ matrix.os }}
    steps:
__CI_OTHER_STEPS__
__CI_MAC_CRASH_REPORTS__
    timeout-minutes: 150
  native_media:
    if: github.event_name == 'workflow_dispatch' && inputs.native_media_runner && inputs.native_media_runner != 'full'
    runs-on: ${{ inputs.native_media_runner }}
    steps:
    - name: steps::checkout_repo
      uses: actions/checkout@v7.0.0
    - name: steps::setup_rust
      run: rustup toolchain install __RUST_VERSION__ --profile minimal --component clippy,rustfmt
__CI_OTHER_LINUX_SETUP__
__CI_NATIVE_WORKER_TESTS__
__CI_MEDIA_INTEGRATION__
__CI_MAC_CRASH_REPORTS__
    timeout-minutes: 150
  flathub_package:
    needs: changes
    if: (inputs.native_media_runner || 'full') == 'full' && needs.changes.outputs.native == 'true'
    strategy:
      fail-fast: false
      matrix:
        os: [ubuntu-24.04, ubuntu-24.04-arm]
    runs-on: ${{ matrix.os }}
    steps:
    - name: steps::checkout_repo
      uses: actions/checkout@v7.0.0
      with:
        persist-credentials: false
    - name: steps::setup_rust
      run: rustup toolchain install __RUST_VERSION__ --profile minimal --component clippy,rustfmt
    - name: ci::setup_flathub
      run: |
        sudo apt-get update
        sudo apt-get install -y flatpak flatpak-builder
        flatpak remote-add --user --if-not-exists flathub https://flathub.org/repo/flathub.flatpakrepo
        flatpak install --user --no-related -y --noninteractive flathub \
          org.freedesktop.Platform//25.08 org.freedesktop.Sdk//25.08 \
          org.freedesktop.Sdk.Extension.rust-stable//25.08 org.freedesktop.Platform.codecs-extra//25.08-extra
    - name: ci::build_and_test_flathub_package
      run: dbus-run-session -- python3 script/test-flathub-package.py
    timeout-minutes: 120
";

fn restore_cargo_cache_step(job_key: &str) -> String {
    format!(
        "    - name: steps::restore_cargo_cache
      id: cargo-cache
      uses: actions/cache/restore@v6.1.0
      with:
        path: |
          ~/.cargo/registry/cache
          ~/.cargo/git/db
          target
        key: cargo-v1-{job_key}-${{{{ runner.os }}}}-${{{{ runner.arch }}}}-${{{{ hashFiles('Cargo.lock', '.cargo/config.toml', 'rust-toolchain.toml', 'vendor/gpui-ce/Cargo.toml', 'vendor/gpui-ce/Cargo.lock', 'vendor/gpui-ce/crates/**') }}}}
        restore-keys: cargo-v1-{job_key}-${{{{ runner.os }}}}-${{{{ runner.arch }}}}-"
    )
}

const SAVE_CARGO_CACHE_STEP: &str = "    - name: steps::prune_cargo_cache
      if: github.event_name == 'push' && github.ref == 'refs/heads/master' && steps.cargo-cache.outputs.cache-hit != 'true'
      shell: bash
      run: python script/ci-cargo-cache.py
    - name: steps::save_cargo_cache
      if: github.event_name == 'push' && github.ref == 'refs/heads/master' && steps.cargo-cache.outputs.cache-hit != 'true'
      uses: actions/cache/save@v6.1.0
      with:
        path: |
          ~/.cargo/registry/cache
          ~/.cargo/git/db
          target
        key: ${{ steps.cargo-cache.outputs.cache-primary-key }}";

const CI_BASE_RUST_STEPS: &str = "    - name: steps::checkout_repo
      uses: actions/checkout@v7.0.0
      with:
        persist-credentials: false
    - name: steps::setup_rust
      run: rustup toolchain install __RUST_VERSION__ --profile minimal --component clippy,rustfmt";

fn ci_xtask_steps() -> String {
    let worker_steps = ci_native_worker_tests();
    let media_steps = ci_media_test_steps(false);
    let setup_and_lint = add_step_condition(
        &format!(
            "{CI_BASE_RUST_STEPS}
    - name: security::validate_workflow_syntax
      run: |
        mkdir -p target/actionlint
        curl --fail --location --proto '=https' --tlsv1.2 \\
          --output target/actionlint/actionlint.tar.gz \\
          https://github.com/rhysd/actionlint/releases/download/v__ACTIONLINT_VERSION__/actionlint___ACTIONLINT_VERSION___linux_amd64.tar.gz
        echo '__ACTIONLINT_LINUX_X86_64_SHA256__  target/actionlint/actionlint.tar.gz' | sha256sum --check --strict
        tar --extract --gzip --file target/actionlint/actionlint.tar.gz --directory target/actionlint actionlint
        target/actionlint/actionlint -color"
        ),
        "needs.changes.outputs.native == 'true' || needs.changes.outputs.workflows == 'true'",
    );
    let workflow_only = "    - name: ci::check_workflows_only
      if: needs.changes.outputs.native != 'true' && needs.changes.outputs.workflows == 'true'
      run: cargo xtask workflows --check && git diff --check";
    let native_steps = add_step_condition(
        &format!(
            "{}
{}
{worker_steps}
    - name: security::install_cargo_deny
      run: |
        mkdir -p target/tools
        curl --fail --location --retry 3 --proto '=https' --tlsv1.2 \\
          --output target/tools/cargo-deny.tar.gz \\
          https://github.com/EmbarkStudios/cargo-deny/releases/download/__CARGO_DENY_VERSION__/cargo-deny-__CARGO_DENY_VERSION__-x86_64-unknown-linux-musl.tar.gz
        echo '__CARGO_DENY_LINUX_X86_64_SHA256__  target/tools/cargo-deny.tar.gz' | sha256sum --check --strict
        tar --extract --gzip --file target/tools/cargo-deny.tar.gz --directory target/tools \\
          --strip-components=1 cargo-deny-__CARGO_DENY_VERSION__-x86_64-unknown-linux-musl/cargo-deny
    - name: security::cargo_deny
      run: PATH=\"$PWD/target/tools:$PATH\" cargo deny check
    - name: security::install_cargo_audit
      run: |
        mkdir -p target/tools
        curl --fail --location --retry 3 --proto '=https' --tlsv1.2 \\
          --output target/tools/cargo-audit.tgz \\
          https://github.com/rustsec/rustsec/releases/download/cargo-audit/v__CARGO_AUDIT_VERSION__/cargo-audit-x86_64-unknown-linux-musl-v__CARGO_AUDIT_VERSION__.tgz
        echo '__CARGO_AUDIT_LINUX_X86_64_SHA256__  target/tools/cargo-audit.tgz' | sha256sum --check --strict
        tar --extract --gzip --file target/tools/cargo-audit.tgz --directory target/tools \\
          --strip-components=1 cargo-audit-x86_64-unknown-linux-musl-v__CARGO_AUDIT_VERSION__/cargo-audit
    - name: security::cargo_audit
      run: |
        PATH=\"$PWD/target/tools:$PATH\" cargo audit --deny unmaintained --deny unsound --no-yanked \\
          --ignore RUSTSEC-2024-0384 \\
          --ignore RUSTSEC-2024-0436 \\
          --ignore RUSTSEC-2026-0192 \\
          --ignore RUSTSEC-2026-0194 \\
          --ignore RUSTSEC-2026-0195 \\
          --ignore RUSTSEC-2026-0206 \\
          --ignore RUSTSEC-2026-0370 \\
          --ignore RUSTSEC-2026-0371 \\
          --ignore RUSTSEC-2026-0372 \\
          --ignore RUSTSEC-2026-0543
    - name: ci::run_documented_gate
      run: cargo xtask ci
{media_steps}
{SAVE_CARGO_CACHE_STEP}",
            linux_ci_setup_step(),
            restore_cargo_cache_step("linux-ci"),
        ),
        "needs.changes.outputs.native == 'true'",
    );
    format!("{setup_and_lint}\n{workflow_only}\n{native_steps}")
}

fn ci_macos_steps() -> String {
    format!(
        "{CI_BASE_RUST_STEPS}
{}
{}
    - name: ci::check_macos
      run: cargo check --manifest-path frame-app/Cargo.toml --locked
{}
{SAVE_CARGO_CACHE_STEP}",
        restore_cargo_cache_step("macos"),
        ci_native_worker_tests(),
        ci_media_test_steps(true),
    )
}

fn ci_windows_steps() -> String {
    add_step_condition(
        &format!(
            "{CI_BASE_RUST_STEPS}
{}
{}
    - name: ci::check_windows
      run: cargo check --manifest-path frame-app/Cargo.toml --locked
{}
    - name: ci::build_windows_release
      run: cargo build --manifest-path frame-app/Cargo.toml --target x86_64-pc-windows-msvc --release --locked
    - name: ci::verify_windows_gui_subsystem
      shell: pwsh
      run: ./script/check-windows-subsystem.ps1 -Path ./target/x86_64-pc-windows-msvc/release/frame.exe
    - name: ci::test_windows_process_launch
      run: 'cargo test --manifest-path frame-app/Cargo.toml --target x86_64-pc-windows-msvc --release --config profile.release.lto=false --config profile.release.codegen-units=16 --locked --lib process_launch::windows_tests:: -- --test-threads=1'
{SAVE_CARGO_CACHE_STEP}",
            restore_cargo_cache_step("windows"),
            ci_native_worker_tests(),
            ci_media_test_steps(true),
        ),
        "needs.changes.outputs.native == 'true'",
    )
}

fn ci_other_arch_steps() -> String {
    format!(
        "{CI_BASE_RUST_STEPS}
{}
{}
{}
{}
{SAVE_CARGO_CACHE_STEP}",
        linux_ci_setup_step().replace(
            "      run: |",
            "      if: runner.os == 'Linux'\n      run: |"
        ),
        restore_cargo_cache_step("other-${{ matrix.os }}"),
        ci_native_worker_tests(),
        ci_media_test_steps(true),
    )
}

fn ci_workflow() -> String {
    render_workflow(
        &CI_WORKFLOW_TEMPLATE
            .replace("__CI_XTASK_STEPS__", &ci_xtask_steps())
            .replace("__CI_MACOS_STEPS__", &ci_macos_steps())
            .replace("__CI_WINDOWS_STEPS__", &ci_windows_steps())
            .replace("__CI_OTHER_STEPS__", &ci_other_arch_steps())
            .replace("__CI_NATIVE_WORKER_TESTS__", CI_NATIVE_WORKER_TESTS)
            .replace("__CI_MAC_CRASH_REPORTS__", CI_MAC_CRASH_REPORTS)
            .replace(
                "__CI_OTHER_LINUX_SETUP__",
                &linux_ci_setup_step().replace(
                    "      run: |",
                    "      if: runner.os == 'Linux'\n      run: |",
                ),
            )
            .replace("__CI_MEDIA_INTEGRATION__", CI_MEDIA_INTEGRATION),
    )
}

const RESTORE_MEDIA_SDK_CACHE: &str = "    - name: steps::media_sdk_cache_key
      id: sdk-cache-key
      if: runner.os == 'macOS'
      shell: bash
      run: echo \"os_major=$(sw_vers -productVersion | cut -d. -f1)\" >> \"$GITHUB_OUTPUT\"
    - name: steps::restore_sdk_cache
      id: sdk-cache
      if: runner.os == 'macOS'
      uses: actions/cache/restore@v6.1.0
      with:
        path: target/media-sdk/archives
        key: libav-macos-${{ runner.arch }}-os${{ steps.sdk-cache-key.outputs.os_major }}-${{ hashFiles('packaging/media/**', 'script/media-worker.py') }}
        restore-keys: libav-macos-${{ runner.arch }}-os${{ steps.sdk-cache-key.outputs.os_major }}-";

const SAVE_MEDIA_SDK_CACHE: &str = "    - name: ci::save_sdk_cache
      if: runner.os == 'macOS' && steps.sdk-cache.outputs.cache-hit != 'true'
      uses: actions/cache/save@v6.1.0
      with:
        path: target/media-sdk/archives
        key: ${{ steps.sdk-cache.outputs.cache-primary-key }}";

const CI_NATIVE_WORKER_TESTS: &str = "__RESTORE_MEDIA_SDK_CACHE__
    - name: ci::setup_media_sdk
      run: python script/media-worker.py setup-ci
__SAVE_MEDIA_SDK_CACHE__
    - name: ci::build_media_worker
      run: cargo build --locked --package frame-media
    - name: ci::test_media_worker
      run: cargo test --locked --package frame-media";

fn ci_native_worker_tests() -> String {
    CI_NATIVE_WORKER_TESTS
        .replace("__RESTORE_MEDIA_SDK_CACHE__", RESTORE_MEDIA_SDK_CACHE)
        .replace("__SAVE_MEDIA_SDK_CACHE__", SAVE_MEDIA_SDK_CACHE)
}

const FFMPEG_CACHE_STEPS: &str = "    - name: steps::restore_ffmpeg_cache
      id: ffmpeg-cache
      uses: actions/cache/restore@v6.1.0
      with:
        path: frame-app/resources/binaries
        key: ffmpeg-v1-${{ runner.os }}-${{ runner.arch }}-__FFMPEG_VERSION__-__FFMPEG_CACHE_DIGEST__
    - name: ci::setup_ffmpeg
      run: cargo xtask setup-ffmpeg
    - name: steps::save_ffmpeg_cache
      if: github.event_name == 'push' && github.ref == 'refs/heads/master' && steps.ffmpeg-cache.outputs.cache-hit != 'true'
      uses: actions/cache/save@v6.1.0
      with:
        path: frame-app/resources/binaries
        key: ${{ steps.ffmpeg-cache.outputs.cache-primary-key }}";

const CI_MAC_CRASH_REPORTS: &str = "    - name: ci::upload_worker_crash_reports
      if: failure() && runner.os == 'macOS'
      uses: actions/upload-artifact@v7.0.1
      with:
        name: frame-media-crashes-${{ runner.arch }}-attempt-${{ github.run_attempt }}
        path: |
          ~/Library/Logs/DiagnosticReports/frame-media*.ips
          ~/Library/Logs/DiagnosticReports/frame-media*.crash
        if-no-files-found: warn";

const CI_MEDIA_INTEGRATION: &str = "    - name: ci::setup_ffmpeg
      run: cargo xtask setup-ffmpeg
    - name: ci::test_media_conversions
      run: cargo test --locked -p frame-core --test media_integration -- --ignored --test-threads=1";

fn ci_media_test_steps(include_app_unit_tests: bool) -> String {
    let app_unit_tests = if include_app_unit_tests {
        "    - name: ci::test_app\n      run: cargo test --locked -p frame-app --lib\n"
    } else {
        ""
    };
    format!(
        "{FFMPEG_CACHE_STEPS}
    - name: ci::test_media_conversions
      run: cargo test --locked -p frame-core --test media_integration -- --ignored --test-threads=1
{app_unit_tests}    - name: ci::test_conversion_runner
      run: cargo test --locked -p frame-app --lib conversion_runner -- --ignored --test-threads=1
    - name: ci::test_frame_export
      run: cargo test --locked -p frame-app --lib frame_export -- --ignored --test-threads=1
    - name: ci::build_app_qa
      run: cargo build --locked --package frame-app --features qa-harness --bin frame-qa
    - name: ci::test_worker_packaging
      env:
        FRAME_TEST_QA_RELOCATION: '1'
      run: python -B -m unittest discover -s script/tests -p test_media_worker.py -v
    - name: ci::test_app_package_pipeline
      run: cargo test --locked -p frame-app --features qa-harness --test qa_harness -- --include-ignored --test-threads=1"
    )
}

fn hevc_comparison_workflow() -> String {
    render_workflow(
        &r"# Generated from xtask::workflows::hevc_comparison
# Rebuild with `cargo xtask workflows`.
name: hevc runtime comparison
on:
  workflow_dispatch:
  pull_request:
    paths:
      - '.github/workflows/hevc-runtime-comparison.yml'
      - 'script/compare-hevc-runtimes.py'
      - 'frame-core/tests/fixtures/hevc-runtime-comparison/**'
      - 'frame-core/tests/media_integration.rs'
permissions:
  contents: read
concurrency:
  group: hevc-comparison-${{ github.event.pull_request.number || github.ref }}
  cancel-in-progress: true
jobs:
  compare:
    name: HEVC comparison (${{ matrix.os }})
    strategy:
      fail-fast: false
      matrix:
        os: [ubuntu-22.04, windows-2022, macos-15]
    runs-on: ${{ matrix.os }}
    steps:
    - name: steps::checkout_repo
      uses: actions/checkout@v7.0.0
      with:
        persist-credentials: false
    - name: steps::setup_rust
      run: rustup toolchain install __RUST_VERSION__ --profile minimal --component clippy,rustfmt
__HEVC_LINUX_SETUP__
    - name: comparison::run_both_original_packages
      run: python script/compare-hevc-runtimes.py --repetitions 20
    - name: comparison::retain_all_results
      if: always()
      uses: actions/upload-artifact@v7.0.1
      with:
        name: hevc-comparison-${{ matrix.os }}
        path: target/hevc-runtime-comparison/results
        if-no-files-found: error
        retention-days: 30
    timeout-minutes: 40
"
        .replace(
            "__HEVC_LINUX_SETUP__",
            &linux_ci_setup_step().replace(
                "      run: |",
                "      if: runner.os == 'Linux'\n      run: |",
            ),
        ),
    )
}

fn website_workflow() -> String {
    render_workflow(
        r#"# Generated from xtask::workflows::website
# Rebuild with `cargo xtask workflows`.
name: website
on:
  pull_request:
  push:
    branches:
      - master
permissions:
  contents: read
concurrency:
  group: website-${{ github.event.pull_request.number || github.ref }}
  cancel-in-progress: true
jobs:
  website_checks:
    name: website checks
    runs-on: ubuntu-24.04
    defaults:
      run:
        working-directory: website
    env:
      WRANGLER_SEND_METRICS: 'false'
    steps:
    - name: steps::checkout_repo
      uses: actions/checkout@v7.0.0
      with:
        fetch-depth: 2
    - name: website::detect_changes
      id: changes
      working-directory: .
      env:
        CI_BEFORE_SHA: ${{ github.event.before }}
      run: python3 script/ci-changes.py --github-output
    - name: website::skip_notice
      if: steps.changes.outputs.website != 'true'
      run: echo "Skipping website checks (no website changes)."
    - name: steps::setup_node
      if: steps.changes.outputs.website == 'true'
      uses: actions/setup-node@v7.1.0
      with:
        node-version-file: website/.nvmrc
        package-manager-cache: false
    - name: steps::setup_pnpm
      id: pnpm-setup
      if: steps.changes.outputs.website == 'true'
      run: |
        node --input-type=commonjs -e '
          const { execFileSync } = require("node:child_process");
          const { packageManager } = require("./package.json");
          if (!/^pnpm@\d+\.\d+\.\d+$/.test(packageManager)) {
            throw new Error("website/package.json must pin an exact pnpm version");
          }
          execFileSync("npm", ["install", "--global", packageManager], { stdio: "inherit" });
        '
        echo "store_dir=$(pnpm store path --silent)" >> "$GITHUB_OUTPUT"
    - name: steps::restore_pnpm_cache
      id: pnpm-cache
      if: steps.changes.outputs.website == 'true'
      uses: actions/cache/restore@v6.1.0
      with:
        path: ${{ steps.pnpm-setup.outputs.store_dir }}
        key: pnpm-v1-${{ runner.os }}-${{ runner.arch }}-${{ hashFiles('website/pnpm-lock.yaml') }}
        restore-keys: pnpm-v1-${{ runner.os }}-${{ runner.arch }}-
    - name: website::install
      if: steps.changes.outputs.website == 'true'
      run: pnpm install --frozen-lockfile
    - name: website::check
      if: steps.changes.outputs.website == 'true'
      run: pnpm check
    - name: website::test
      if: steps.changes.outputs.website == 'true'
      run: pnpm test
    - name: website::build
      if: steps.changes.outputs.website == 'true'
      run: pnpm build
    - name: website::verify_worker_bundle
      if: steps.changes.outputs.website == 'true'
      run: pnpm exec wrangler deploy --dry-run --outdir .wrangler/dry-run
    - name: steps::save_pnpm_cache
      if: steps.changes.outputs.website == 'true' && github.event_name == 'push' && github.ref == 'refs/heads/master' && steps.pnpm-cache.outputs.cache-hit != 'true'
      uses: actions/cache/save@v6.1.0
      with:
        path: ${{ steps.pnpm-setup.outputs.store_dir }}
        key: ${{ steps.pnpm-cache.outputs.cache-primary-key }}
    timeout-minutes: 20
"#,
    )
}

fn dependency_review_workflow() -> String {
    render_workflow(
        r"# Generated from xtask::workflows::dependency_review
# Rebuild with `cargo xtask workflows`.
name: dependency review
on:
  pull_request:
permissions:
  contents: read
jobs:
  dependency_review:
    name: dependency review
    runs-on: ubuntu-22.04
    steps:
    - name: security::review_dependency_changes
      uses: actions/dependency-review-action@v5.0.0
      with:
        fail-on-severity: moderate
        comment-summary-in-pr: never
    timeout-minutes: 10
",
    )
}

fn codeql_workflow() -> String {
    render_workflow(
        r"# Generated from xtask::workflows::codeql
# Rebuild with `cargo xtask workflows`.
name: codeql
on:
  pull_request:
  push:
    branches:
      - master
  schedule:
    - cron: '23 4 * * 3'
permissions:
  contents: read
  security-events: write
concurrency:
  group: codeql-${{ github.workflow }}-${{ github.event.pull_request.number || github.ref }}
  cancel-in-progress: true
jobs:
  analyze:
    name: codeql rust
    runs-on: ubuntu-22.04
    steps:
    - name: steps::checkout_repo
      uses: actions/checkout@v7.0.0
      with:
        fetch-depth: 2
        persist-credentials: false
    - name: security::detect_changes
      id: changes
      env:
        CI_BEFORE_SHA: ${{ github.event.before }}
      run: python3 script/ci-changes.py --github-output
    - name: security::skip_codeql_notice
      if: steps.changes.outputs.codeql_rust != 'true'
      run: echo 'Skipping CodeQL Rust scan (no Rust changes).'
    - name: security::initialize_codeql
      if: steps.changes.outputs.codeql_rust == 'true'
      uses: github/codeql-action/init@v4.37.1
      with:
        languages: rust
        build-mode: none
        queries: security-extended
    - name: security::analyze_code
      if: steps.changes.outputs.codeql_rust == 'true'
      uses: github/codeql-action/analyze@v4.37.1
      with:
        category: /language:rust
    timeout-minutes: 30
  analyze_website:
    name: codeql website
    runs-on: ubuntu-24.04
    steps:
    - name: steps::checkout_repo
      uses: actions/checkout@v7.0.0
      with:
        fetch-depth: 2
    - name: security::detect_changes
      id: changes
      env:
        CI_BEFORE_SHA: ${{ github.event.before }}
      run: python3 script/ci-changes.py --github-output
    - name: security::skip_codeql_website_notice
      if: steps.changes.outputs.codeql_website != 'true'
      run: echo 'Skipping CodeQL website scan (no website changes).'
    - name: security::initialize_codeql_website
      if: steps.changes.outputs.codeql_website == 'true'
      uses: github/codeql-action/init@v4.37.1
      with:
        languages: javascript-typescript
        build-mode: none
        queries: security-extended
        config: |
          paths:
            - website
    - name: security::analyze_website
      if: steps.changes.outputs.codeql_website == 'true'
      uses: github/codeql-action/analyze@v4.37.1
      with:
        category: /language:javascript-typescript/website
    timeout-minutes: 20
",
    )
}

fn run_bundling_workflow() -> String {
    let header = "\
# Generated from xtask::workflows::run_bundling
# Rebuild with `cargo xtask workflows`.
name: run_bundling
env:
  CARGO_TERM_COLOR: always
  RUST_BACKTRACE: '1'
on:
  workflow_dispatch:
  pull_request:
    types:
      - labeled
permissions:
  contents: read
";

    let jobs = [
        linux_job("x86_64", "ubuntu-22.04"),
        linux_job("aarch64", "ubuntu-22.04-arm"),
        macos_job("x86_64", "x86_64-apple-darwin", "macos-26-intel"),
        macos_job("aarch64", "aarch64-apple-darwin", "macos-26"),
        windows_job("x86_64", "windows-2022"),
    ]
    .join("");

    render_workflow(&format!("{header}jobs:\n{jobs}"))
}

const fn bundle_if_expression() -> &'static str {
    "      github.event_name == 'workflow_dispatch' ||\n      (github.event.action == 'labeled' && github.event.label.name == 'run-bundling')"
}

const fn checkout_step() -> &'static str {
    r"    - name: steps::checkout_repo
      uses: actions/checkout@v7.0.0
      with:
        persist-credentials: false
"
}

const fn setup_rust_step() -> &'static str {
    r"    - name: steps::setup_rust
      run: rustup toolchain install __RUST_VERSION__ --profile minimal --component clippy,rustfmt
"
}

const fn setup_dmgbuild_step() -> &'static str {
    r"    - name: steps::setup_dmgbuild
      shell: bash
      run: |
        python3 -m pip install \
          --disable-pip-version-check \
          --no-deps \
          --require-hashes \
          --target target/dmgbuild \
          --requirement packaging/macos/dmgbuild-requirements.txt
"
}

fn linux_job(arch: &str, runner: &str) -> String {
    let appimagetool_arch = arch;
    let linux_packages = "clang curl desktop-file-utils file libfontconfig1-dev libfreetype6-dev libx11-dev libxkbcommon-dev libxkbcommon-x11-dev libxcb1-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libasound2-dev libdrm-dev pkg-config patchelf zsync flatpak flatpak-builder";
    let bundle_args = "--all";
    let timeout_minutes = 90;

    format!(
        r#"  bundle_linux_{arch}:
    if: |-
{if_expression}
    runs-on: {runner}
    environment: run-bundling
    env:
      CARGO_INCREMENTAL: 0
    steps:
{checkout}{rust}    - name: steps::setup_linux
      run: |
        sudo apt-get update
        sudo apt-get install -y {linux_packages}
        flatpak remote-add --user --if-not-exists flathub https://flathub.org/repo/flathub.flatpakrepo
        flatpak install --user --no-related -y --noninteractive flathub org.freedesktop.Platform//24.08 org.freedesktop.Sdk//24.08
    - name: steps::setup_appimagetool
      run: |
        curl --fail --location --proto '=https' --tlsv1.2 --output /tmp/appimagetool.AppImage https://github.com/AppImage/appimagetool/releases/download/__APPIMAGETOOL_VERSION__/appimagetool-{appimagetool_arch}.AppImage
        echo '__APPIMAGETOOL_{appimagetool_sha_name}_SHA256__  /tmp/appimagetool.AppImage' | sha256sum --check --strict
        chmod +x /tmp/appimagetool.AppImage
    - name: ./script/bundle-linux
      env:
        APPIMAGETOOL: /tmp/appimagetool.AppImage
      run: dbus-run-session -- ./script/bundle-linux {bundle_args}
    - name: run_bundling::verify_appimage_update_information
      shell: bash
      run: |
        expected='gh-releases-zsync|66HEX|frame|latest|Frame-{arch}.AppImage.zsync'
        actual="$(target/release/Frame-{arch}.AppImage --appimage-updateinformation)"
        test "$actual" = "$expected"
        test -s target/release/Frame-{arch}.AppImage.zsync
    - name: run_bundling::verify_extracted_linux_packages
      shell: bash
      run: |
        output="$GITHUB_WORKSPACE/target/release"
        cd "$RUNNER_TEMP"
        tar -xzf "$output/frame-linux-{arch}.tar.gz"
        "$output/Frame-{arch}.AppImage" --appimage-extract >/dev/null
        for root in frame.app squashfs-root/usr; do
          python3 "$GITHUB_WORKSPACE/script/media-worker.py" verify --bin-dir "$root/bin" --lib-dir "$root/lib" --package-root "$root"
        done
    - name: run_bundling::verify_installed_devel_flatpak
      shell: bash
      run: |
        flatpak install --user --noninteractive -y target/release/Frame-{arch}.flatpak
        dbus-run-session -- flatpak run --user --filesystem="$GITHUB_WORKSPACE/script:ro" --env=PATH= \
          --command=/usr/bin/python3 io.github._66HEX.Frame.Devel//devel "$GITHUB_WORKSPACE/script/media-worker.py" \
          verify --target {arch}-unknown-linux-gnu --bin-dir /app/bin --lib-dir /app/lib --package-root /app
    - name: run_bundling::upload_artifact
      uses: actions/upload-artifact@v7.0.1
      with:
        name: frame-linux-{arch}.tar.gz
        path: target/release/frame-linux-{arch}.tar.gz
        if-no-files-found: error
    - name: run_bundling::upload_appimage_artifact
      uses: actions/upload-artifact@v7.0.1
      with:
        name: Frame-{arch}.AppImage
        path: target/release/Frame-{arch}.AppImage
        if-no-files-found: error
    - name: run_bundling::upload_appimage_zsync_artifact
      uses: actions/upload-artifact@v7.0.1
      with:
        name: Frame-{arch}.AppImage.zsync
        path: target/release/Frame-{arch}.AppImage.zsync
        if-no-files-found: error
    timeout-minutes: {timeout_minutes}
"#,
        if_expression = bundle_if_expression(),
        checkout = checkout_step(),
        rust = setup_rust_step(),
        appimagetool_arch = appimagetool_arch,
        appimagetool_sha_name = arch.to_ascii_uppercase(),
        linux_packages = linux_packages,
        bundle_args = bundle_args,
        timeout_minutes = timeout_minutes,
    )
}

fn macos_job(arch: &str, target: &str, runner: &str) -> String {
    format!(
        r"  bundle_macos_{arch}:
    if: |-
{if_expression}
    runs-on: {runner}
    environment: run-bundling
    env:
      CARGO_INCREMENTAL: 0
    steps:
{checkout}{rust}{dmgbuild}__RESTORE_MEDIA_SDK_CACHE__
    - name: steps::restore_cargo_bundle_cache
      id: cargo-bundle-cache
      uses: actions/cache/restore@v6.1.0
      with:
        path: ~/.cargo/bin/cargo-bundle
        key: cargo-bundle-${{{{ runner.os }}}}-${{{{ runner.arch }}}}-__CARGO_BUNDLE_VERSION__
    - name: steps::install_cargo_bundle
      if: steps.cargo-bundle-cache.outputs.cache-hit != 'true'
      run: cargo install cargo-bundle --version __CARGO_BUNDLE_VERSION__ --locked
    - name: steps::save_cargo_bundle_cache
      if: steps.cargo-bundle-cache.outputs.cache-hit != 'true'
      uses: actions/cache/save@v6.1.0
      with:
        path: ~/.cargo/bin/cargo-bundle
        key: ${{{{ steps.cargo-bundle-cache.outputs.cache-primary-key }}}}
    - name: ./script/bundle-mac
      env:
        PYTHONPATH: target/dmgbuild
      run: ./script/bundle-mac {target}
__SAVE_MEDIA_SDK_CACHE__
    - name: run_bundling::upload_artifact
      uses: actions/upload-artifact@v7.0.1
      with:
        name: Frame-{arch}.dmg
        path: target/{target}/release/Frame-{arch}.dmg
        if-no-files-found: error
    - name: run_bundling::upload_update_artifact
      uses: actions/upload-artifact@v7.0.1
      with:
        name: Frame-{arch}.app.zip
        path: target/{target}/release/Frame-{arch}.app.zip
        if-no-files-found: error
    timeout-minutes: 150
",
        if_expression = bundle_if_expression(),
        checkout = checkout_step(),
        rust = setup_rust_step(),
        dmgbuild = setup_dmgbuild_step(),
    )
}

fn windows_job(arch: &str, runner: &str) -> String {
    format!(
        r#"  bundle_windows_{arch}:
    if: |-
{if_expression}
    runs-on: {runner}
    environment: run-bundling
    env:
      CARGO_INCREMENTAL: 0
    steps:
{checkout}{rust}    - name: steps::setup_inno
      shell: pwsh
      run: choco install innosetup --version __INNO_SETUP_VERSION__ --no-progress --yes
    - name: ./script/bundle-windows.ps1
      shell: pwsh
      run: ./script/bundle-windows.ps1 -Architecture {arch}
    - name: run_bundling::verify_installed_windows_package
      shell: pwsh
      run: |
        $installed = Join-Path $env:RUNNER_TEMP 'Frame media package'
        $argsList = @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/SP-', ('/DIR="' + $installed + '"'))
        $setup = Start-Process ./target/Frame-{arch}.exe -ArgumentList $argsList -PassThru -Wait
        if ($setup.ExitCode -ne 0) {{ throw "Frame installer exited $($setup.ExitCode)" }}
        python script/media-worker.py verify --bin-dir $installed --lib-dir $installed --package-root $installed
    - name: run_bundling::upload_artifact
      uses: actions/upload-artifact@v7.0.1
      with:
        name: Frame-{arch}.exe
        path: target/Frame-{arch}.exe
        if-no-files-found: error
    timeout-minutes: 60
"#,
        if_expression = bundle_if_expression(),
        checkout = checkout_step(),
        rust = setup_rust_step(),
    )
}

#[expect(
    clippy::too_many_lines,
    reason = "The generated GitHub Actions workflow is kept as one raw template for easier diffing against YAML output."
)]
fn release_workflow() -> String {
    let workflow = r#"# Generated from xtask::workflows::release
# Rebuild with `cargo xtask workflows`.
name: release
env:
  CARGO_TERM_COLOR: always
  RUST_BACKTRACE: '1'
on:
  push:
    tags:
      - '[0-9]*.[0-9]*.[0-9]*'
      - '!*-*'
  workflow_dispatch:
    inputs:
      tag:
        description: Release tag to publish, without a v prefix.
        required: true
permissions:
  contents: read
  actions: read
concurrency:
  group: release-${{ github.event_name == 'workflow_dispatch' && inputs.tag || github.ref_name }}
  cancel-in-progress: false
jobs:
  prepare_release:
    runs-on: ubuntu-22.04
    outputs:
      commit_sha: ${{ steps.release.outputs.commit_sha }}
      tag: ${{ steps.release.outputs.tag }}
      tag_object_sha: ${{ steps.release.outputs.tag_object_sha }}
      version: ${{ steps.release.outputs.version }}
    steps:
    - name: release::resolve_and_verify_signed_tag
      id: release
      env:
        GH_TOKEN: ${{ github.token }}
        REQUESTED_TAG: ${{ github.event_name == 'workflow_dispatch' && inputs.tag || github.ref_name }}
      shell: bash
      run: |
        set -euo pipefail
        tag="$REQUESTED_TAG"
        if [[ ! "$tag" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
          echo "::error::Release tag must be stable semver without a v prefix: $tag" >&2
          exit 1
        fi
        if [[ "$GITHUB_EVENT_NAME" == workflow_dispatch && "$GITHUB_REF" != "refs/tags/$tag" ]]; then
          echo "::error::A manual release must be dispatched from the exact requested tag ref." >&2
          exit 1
        fi

        ref_json="$(gh api "repos/$GITHUB_REPOSITORY/git/ref/tags/$tag")"
        if [[ "$(jq -r '.object.type' <<<"$ref_json")" != "tag" ]]; then
          echo "::error::Release tag must be an annotated, signed tag." >&2
          exit 1
        fi
        tag_object_sha="$(jq -r '.object.sha' <<<"$ref_json")"
        tag_json="$(gh api "repos/$GITHUB_REPOSITORY/git/tags/$tag_object_sha")"
        if [[ "$(jq -r '.verification.verified' <<<"$tag_json")" != "true" ]]; then
          reason="$(jq -r '.verification.reason' <<<"$tag_json")"
          echo "::error::GitHub did not verify the tag signature: $reason" >&2
          exit 1
        fi
        if [[ "$(jq -r '.object.type' <<<"$tag_json")" != "commit" ]]; then
          echo "::error::Signed tag does not point directly to a commit." >&2
          exit 1
        fi
        commit_sha="$(jq -r '.object.sha' <<<"$tag_json")"

        if gh api "repos/$GITHUB_REPOSITORY/releases/tags/$tag" >/dev/null 2>&1; then
          echo "::error::A GitHub release already exists for $tag; release assets are immutable." >&2
          exit 1
        fi
        {
          echo "commit_sha=$commit_sha"
          echo "tag=$tag"
          echo "tag_object_sha=$tag_object_sha"
          echo "version=$tag"
        } >> "$GITHUB_OUTPUT"
    - name: steps::checkout_verified_commit
      uses: actions/checkout@v7.0.0
      with:
        ref: ${{ steps.release.outputs.commit_sha }}
        fetch-depth: 0
    - name: release::verify_commit_source_and_ci
      env:
        COMMIT_SHA: ${{ steps.release.outputs.commit_sha }}
        GH_TOKEN: ${{ github.token }}
        TAG: ${{ steps.release.outputs.tag }}
      shell: bash
      run: |
        set -euo pipefail
        git fetch --no-tags origin refs/heads/master:refs/remotes/origin/master
        git merge-base --is-ancestor "$COMMIT_SHA" refs/remotes/origin/master || {
          echo "::error::Release commit is not an ancestor of origin/master." >&2
          exit 1
        }
        test "$(git rev-parse HEAD)" = "$COMMIT_SHA"
        for manifest in frame-app/Cargo.toml frame-core/Cargo.toml frame-media/Cargo.toml frame-updater/Cargo.toml; do
          package="${manifest%/Cargo.toml}"
          version="$(sed -n '/^\[package\]$/,/^\[/s/^version = "\([^"]*\)"$/\1/p' "$manifest" | head -n1)"
          if [[ "$version" != "$TAG" ]]; then
            echo "::error::$package version $version does not match signed tag $TAG." >&2
            exit 1
          fi
        done
        ci_runs="$(gh api --method GET "repos/$GITHUB_REPOSITORY/actions/workflows/ci.yml/runs" \
          -f head_sha="$COMMIT_SHA" -f branch=master -f status=completed -f per_page=100)"
        if ! jq -e --arg sha "$COMMIT_SHA" \
          '[.workflow_runs[] | select(.head_sha == $sha and .head_branch == "master" and .event == "push" and .conclusion == "success")] | length > 0' \
          <<<"$ci_runs" >/dev/null; then
          echo "::error::The verified commit has no successful ci.yml run from a push to master." >&2
          exit 1
        fi
    timeout-minutes: 10

  build_linux_x86_64:
    runs-on: ubuntu-22.04
    needs: prepare_release
    env:
      CARGO_INCREMENTAL: 0
      FRAME_UPDATE_PUBLIC_KEY: ${{ vars.FRAME_UPDATE_PUBLIC_KEY }}
    steps:
    - name: steps::checkout_repo
      uses: actions/checkout@v4
      with:
        ref: ${{ needs.prepare_release.outputs.commit_sha }}
    - name: release::check_public_key
      run: test -n "$FRAME_UPDATE_PUBLIC_KEY"
    - name: steps::setup_rust
      uses: dtolnay/rust-toolchain@stable
    - name: steps::setup_linux
      run: |
        sudo apt-get update
        sudo apt-get install -y clang curl desktop-file-utils file libfontconfig1-dev libfreetype6-dev libx11-dev libxkbcommon-dev libxkbcommon-x11-dev libxcb1-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libasound2-dev libdrm-dev pkg-config patchelf zsync
    - name: steps::setup_appimagetool
      run: |
        curl --fail --location --proto '=https' --tlsv1.2 --output /tmp/appimagetool.AppImage https://github.com/AppImage/appimagetool/releases/download/__APPIMAGETOOL_VERSION__/appimagetool-x86_64.AppImage
        echo '__APPIMAGETOOL_X86_64_SHA256__  /tmp/appimagetool.AppImage' | sha256sum --check --strict
        chmod +x /tmp/appimagetool.AppImage
    - name: ./script/bundle-linux
      env:
        APPIMAGETOOL: /tmp/appimagetool.AppImage
      run: ./script/bundle-linux --tarball --appimage
    - name: release::verify_linux_x86_64_appimage_update_information
      shell: bash
      run: |
        expected='gh-releases-zsync|66HEX|frame|latest|Frame-x86_64.AppImage.zsync'
        actual="$(target/release/Frame-x86_64.AppImage --appimage-updateinformation)"
        test "$actual" = "$expected"
        test -s target/release/Frame-x86_64.AppImage.zsync
    - name: release::upload_linux_x86_64
      uses: actions/upload-artifact@v4
      with:
        name: release-asset-frame-linux-x86_64
        path: target/release/frame-linux-x86_64.tar.gz
        if-no-files-found: error
    - name: release::upload_linux_x86_64_appimage
      uses: actions/upload-artifact@v4
      with:
        name: release-asset-Frame-x86_64-AppImage
        path: target/release/Frame-x86_64.AppImage
        if-no-files-found: error
    - name: release::upload_linux_x86_64_appimage_zsync
      uses: actions/upload-artifact@v4
      with:
        name: release-asset-Frame-x86_64-AppImage-zsync
        path: target/release/Frame-x86_64.AppImage.zsync
        if-no-files-found: error
    timeout-minutes: 90

  build_linux_aarch64:
    runs-on: ubuntu-22.04-arm
    needs: prepare_release
    env:
      CARGO_INCREMENTAL: 0
      FRAME_UPDATE_PUBLIC_KEY: ${{ vars.FRAME_UPDATE_PUBLIC_KEY }}
    steps:
    - name: steps::checkout_repo
      uses: actions/checkout@v4
      with:
        ref: ${{ needs.prepare_release.outputs.commit_sha }}
    - name: release::check_public_key
      run: test -n "$FRAME_UPDATE_PUBLIC_KEY"
    - name: steps::setup_rust
      uses: dtolnay/rust-toolchain@stable
    - name: steps::setup_linux
      run: |
        sudo apt-get update
        sudo apt-get install -y clang curl desktop-file-utils file libfontconfig1-dev libfreetype6-dev libx11-dev libxkbcommon-dev libxkbcommon-x11-dev libxcb1-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libasound2-dev libdrm-dev pkg-config patchelf zsync
    - name: steps::setup_appimagetool
      run: |
        curl --fail --location --proto '=https' --tlsv1.2 --output /tmp/appimagetool.AppImage https://github.com/AppImage/appimagetool/releases/download/__APPIMAGETOOL_VERSION__/appimagetool-aarch64.AppImage
        echo '__APPIMAGETOOL_AARCH64_SHA256__  /tmp/appimagetool.AppImage' | sha256sum --check --strict
        chmod +x /tmp/appimagetool.AppImage
    - name: ./script/bundle-linux
      env:
        APPIMAGETOOL: /tmp/appimagetool.AppImage
      run: ./script/bundle-linux --tarball --appimage
    - name: release::verify_linux_aarch64_appimage_update_information
      shell: bash
      run: |
        expected='gh-releases-zsync|66HEX|frame|latest|Frame-aarch64.AppImage.zsync'
        actual="$(target/release/Frame-aarch64.AppImage --appimage-updateinformation)"
        test "$actual" = "$expected"
        test -s target/release/Frame-aarch64.AppImage.zsync
    - name: release::upload_linux_aarch64
      uses: actions/upload-artifact@v4
      with:
        name: release-asset-frame-linux-aarch64
        path: target/release/frame-linux-aarch64.tar.gz
        if-no-files-found: error
    - name: release::upload_linux_aarch64_appimage
      uses: actions/upload-artifact@v4
      with:
        name: release-asset-Frame-aarch64-AppImage
        path: target/release/Frame-aarch64.AppImage
        if-no-files-found: error
    - name: release::upload_linux_aarch64_appimage_zsync
      uses: actions/upload-artifact@v4
      with:
        name: release-asset-Frame-aarch64-AppImage-zsync
        path: target/release/Frame-aarch64.AppImage.zsync
        if-no-files-found: error
    timeout-minutes: 90

  build_macos_x86_64:
    runs-on: macos-26-intel
    needs: prepare_release
    outputs:
      unsigned_sha256: ${{ steps.unsigned.outputs.sha256 }}
    env:
      CARGO_INCREMENTAL: 0
      FRAME_UPDATE_PUBLIC_KEY: ${{ vars.FRAME_UPDATE_PUBLIC_KEY }}
    steps:
    - name: steps::checkout_repo
      uses: actions/checkout@v4
      with:
        ref: ${{ needs.prepare_release.outputs.commit_sha }}
    - name: release::check_public_key
      run: test -n "$FRAME_UPDATE_PUBLIC_KEY"
    - name: steps::setup_rust
      uses: dtolnay/rust-toolchain@stable
__RESTORE_MEDIA_SDK_CACHE__
    - name: steps::install_cargo_bundle
      run: cargo install cargo-bundle --locked
    - name: release::build_macos_x86_64_unsigned
      run: ./script/bundle-mac -b x86_64-apple-darwin
    - name: release::archive_macos_x86_64_unsigned
      id: unsigned
      run: |
        ditto -c -k --sequesterRsrc --keepParent \
          target/x86_64-apple-darwin/release/bundle/osx/Frame.app \
          target/Frame-x86_64-unsigned.app.zip
        echo "sha256=$(shasum -a 256 target/Frame-x86_64-unsigned.app.zip | awk '{print $1}')" >> "$GITHUB_OUTPUT"
    - name: release::upload_macos_x86_64_unsigned
      uses: actions/upload-artifact@v4
      with:
        name: packaging-input-Frame-x86_64-app
        path: target/Frame-x86_64-unsigned.app.zip
        if-no-files-found: error
        retention-days: 3
    timeout-minutes: 150

  package_macos_x86_64:
    runs-on: macos-26-intel
    needs:
      - prepare_release
      - build_macos_x86_64
    steps:
    - name: steps::checkout_repo
      uses: actions/checkout@v4
      with:
        ref: ${{ needs.prepare_release.outputs.commit_sha }}
    - name: release::download_macos_x86_64_unsigned
      uses: actions/download-artifact@v4
      with:
        name: packaging-input-Frame-x86_64-app
        path: target/packaging-input
    - name: release::extract_macos_x86_64_unsigned
      run: |
        echo '${{ needs.build_macos_x86_64.outputs.unsigned_sha256 }}  target/packaging-input/Frame-x86_64-unsigned.app.zip' | shasum -a 256 --check
        mkdir -p target/x86_64-apple-darwin/release/bundle/osx
        ditto -x -k target/packaging-input/Frame-x86_64-unsigned.app.zip \
          target/x86_64-apple-darwin/release/bundle/osx
        test -d target/x86_64-apple-darwin/release/bundle/osx/Frame.app
    - name: steps::setup_dmgbuild
      shell: bash
      run: |
        python3 -m pip install \
          --disable-pip-version-check \
          --no-deps \
          --require-hashes \
          --target target/dmgbuild \
          --requirement packaging/macos/dmgbuild-requirements.txt
    - name: release::package_macos_x86_64
      env:
        PYTHONPATH: target/dmgbuild
      run: ./script/bundle-mac -p x86_64-apple-darwin
    - name: release::upload_macos_x86_64_dmg
      uses: actions/upload-artifact@v4
      with:
        name: release-asset-Frame-x86_64-dmg
        path: target/x86_64-apple-darwin/release/Frame-x86_64.dmg
        if-no-files-found: error
    - name: release::upload_macos_x86_64_update
      uses: actions/upload-artifact@v4
      with:
        name: release-asset-Frame-x86_64-app-zip
        path: target/x86_64-apple-darwin/release/Frame-x86_64.app.zip
        if-no-files-found: error
    timeout-minutes: 90

  build_macos_aarch64:
    runs-on: macos-26
    needs: prepare_release
    outputs:
      unsigned_sha256: ${{ steps.unsigned.outputs.sha256 }}
    env:
      CARGO_INCREMENTAL: 0
      FRAME_UPDATE_PUBLIC_KEY: ${{ vars.FRAME_UPDATE_PUBLIC_KEY }}
    steps:
    - name: steps::checkout_repo
      uses: actions/checkout@v4
      with:
        ref: ${{ needs.prepare_release.outputs.commit_sha }}
    - name: release::check_public_key
      run: test -n "$FRAME_UPDATE_PUBLIC_KEY"
    - name: steps::setup_rust
      uses: dtolnay/rust-toolchain@stable
__RESTORE_MEDIA_SDK_CACHE__
    - name: steps::install_cargo_bundle
      run: cargo install cargo-bundle --locked
    - name: release::build_macos_aarch64_unsigned
      run: ./script/bundle-mac -b aarch64-apple-darwin
    - name: release::archive_macos_aarch64_unsigned
      id: unsigned
      run: |
        ditto -c -k --sequesterRsrc --keepParent \
          target/aarch64-apple-darwin/release/bundle/osx/Frame.app \
          target/Frame-aarch64-unsigned.app.zip
        echo "sha256=$(shasum -a 256 target/Frame-aarch64-unsigned.app.zip | awk '{print $1}')" >> "$GITHUB_OUTPUT"
    - name: release::upload_macos_aarch64_unsigned
      uses: actions/upload-artifact@v4
      with:
        name: packaging-input-Frame-aarch64-app
        path: target/Frame-aarch64-unsigned.app.zip
        if-no-files-found: error
        retention-days: 3
    timeout-minutes: 150

  package_macos_aarch64:
    runs-on: macos-26
    needs:
      - prepare_release
      - build_macos_aarch64
    steps:
    - name: steps::checkout_repo
      uses: actions/checkout@v4
      with:
        ref: ${{ needs.prepare_release.outputs.commit_sha }}
    - name: release::download_macos_aarch64_unsigned
      uses: actions/download-artifact@v4
      with:
        name: packaging-input-Frame-aarch64-app
        path: target/packaging-input
    - name: release::extract_macos_aarch64_unsigned
      run: |
        echo '${{ needs.build_macos_aarch64.outputs.unsigned_sha256 }}  target/packaging-input/Frame-aarch64-unsigned.app.zip' | shasum -a 256 --check
        mkdir -p target/aarch64-apple-darwin/release/bundle/osx
        ditto -x -k target/packaging-input/Frame-aarch64-unsigned.app.zip \
          target/aarch64-apple-darwin/release/bundle/osx
        test -d target/aarch64-apple-darwin/release/bundle/osx/Frame.app
    - name: steps::setup_dmgbuild
      shell: bash
      run: |
        python3 -m pip install \
          --disable-pip-version-check \
          --no-deps \
          --require-hashes \
          --target target/dmgbuild \
          --requirement packaging/macos/dmgbuild-requirements.txt
    - name: release::package_macos_aarch64
      env:
        PYTHONPATH: target/dmgbuild
      run: ./script/bundle-mac -p aarch64-apple-darwin
    - name: release::upload_macos_aarch64_dmg
      uses: actions/upload-artifact@v4
      with:
        name: release-asset-Frame-aarch64-dmg
        path: target/aarch64-apple-darwin/release/Frame-aarch64.dmg
        if-no-files-found: error
    - name: release::upload_macos_aarch64_update
      uses: actions/upload-artifact@v4
      with:
        name: release-asset-Frame-aarch64-app-zip
        path: target/aarch64-apple-darwin/release/Frame-aarch64.app.zip
        if-no-files-found: error
    timeout-minutes: 90

  build_windows_x86_64:
    runs-on: windows-2022
    needs: prepare_release
    outputs:
      unsigned_sha256: ${{ steps.unsigned.outputs.sha256 }}
    env:
      CARGO_INCREMENTAL: 0
      FRAME_UPDATE_PUBLIC_KEY: ${{ vars.FRAME_UPDATE_PUBLIC_KEY }}
    steps:
    - name: steps::checkout_repo
      uses: actions/checkout@v4
      with:
        ref: ${{ needs.prepare_release.outputs.commit_sha }}
    - name: release::check_public_key
      shell: pwsh
      run: |
        if (-not $env:FRAME_UPDATE_PUBLIC_KEY) { throw "FRAME_UPDATE_PUBLIC_KEY is required" }
    - name: steps::setup_rust
      uses: dtolnay/rust-toolchain@stable
    - name: release::build_windows_x86_64_unsigned
      shell: pwsh
      run: ./script/bundle-windows.ps1 -Architecture x86_64 -PrepareOnly
    - name: release::archive_windows_x86_64_unsigned
      id: unsigned
      shell: pwsh
      run: |
        Compress-Archive -Path target/inno/x86_64/* -DestinationPath target/Frame-x86_64-inno-inputs.zip
        $sha256 = (Get-FileHash target/Frame-x86_64-inno-inputs.zip -Algorithm SHA256).Hash.ToLowerInvariant()
        "sha256=$sha256" >> $env:GITHUB_OUTPUT
    - name: release::upload_windows_x86_64_unsigned
      uses: actions/upload-artifact@v4
      with:
        name: packaging-input-Frame-x86_64-windows
        path: target/Frame-x86_64-inno-inputs.zip
        if-no-files-found: error
        retention-days: 3
    timeout-minutes: 90

  package_windows_x86_64:
    runs-on: windows-2022
    needs:
      - prepare_release
      - build_windows_x86_64
    steps:
    - name: steps::checkout_repo
      uses: actions/checkout@v4
      with:
        ref: ${{ needs.prepare_release.outputs.commit_sha }}
    - name: release::download_windows_x86_64_unsigned
      uses: actions/download-artifact@v4
      with:
        name: packaging-input-Frame-x86_64-windows
        path: target/packaging-input
    - name: release::extract_windows_x86_64_unsigned
      shell: pwsh
      run: |
        $expected = '${{ needs.build_windows_x86_64.outputs.unsigned_sha256 }}'
        $actual = (Get-FileHash target/packaging-input/Frame-x86_64-inno-inputs.zip -Algorithm SHA256).Hash.ToLowerInvariant()
        if ($actual -ne $expected) { throw "Unsigned Windows input digest mismatch: $actual != $expected" }
        Expand-Archive -Path target/packaging-input/Frame-x86_64-inno-inputs.zip -DestinationPath target/inno/x86_64
    - name: steps::setup_inno
      shell: pwsh
      run: choco install innosetup --no-progress -y
    - name: release::package_windows_x86_64
      shell: pwsh
      run: ./script/bundle-windows.ps1 -Architecture x86_64 -PackageOnly
    - name: release::upload_windows_x86_64
      uses: actions/upload-artifact@v4
      with:
        name: release-asset-Frame-x86_64-exe
        path: target/Frame-x86_64.exe
        if-no-files-found: error
    timeout-minutes: 60

  generate_release_metadata:
    runs-on: ubuntu-22.04
    needs:
      - prepare_release
      - build_linux_x86_64
      - build_linux_aarch64
      - package_macos_x86_64
      - package_macos_aarch64
      - package_windows_x86_64
    env:
      TAURI_BRIDGE_RELEASE_TAG: '0.29.3'
    steps:
    - name: steps::checkout_repo
      uses: actions/checkout@v4
      with:
        ref: ${{ needs.prepare_release.outputs.commit_sha }}
    - name: steps::setup_rust
      uses: dtolnay/rust-toolchain@stable
    - name: release::download_build_artifacts
      uses: actions/download-artifact@v4
      with:
        pattern: release-asset-*
        path: target/release-artifacts
        merge-multiple: true
    - name: release::extract_release_notes
      shell: bash
      run: |
        mkdir -p target/release-files
        version="${{ needs.prepare_release.outputs.version }}"
        awk -v ver="[$version]" '/^## / { if (p) { exit }; if ($2 == ver) { p=1; next } } p' CHANGELOG.md > target/release-files/release-notes.md
        if [[ ! -s target/release-files/release-notes.md ]]; then
          echo "::error::CHANGELOG.md has no release notes section for [$version]" >&2
          exit 1
        fi
    - name: release::prepare_flathub_sources
      run: |
        cargo xtask flathub-sources --version "${{ needs.prepare_release.outputs.version }}"
        cp "target/flathub/frame-${{ needs.prepare_release.outputs.version }}-source.tar.gz" target/release-files/
        cp "target/flathub/frame-${{ needs.prepare_release.outputs.version }}-cargo-vendor.tar.gz" target/release-files/
    - name: release::download_tauri_latest_json
      env:
        GH_TOKEN: ${{ github.token }}
      run: |
        gh release download "$TAURI_BRIDGE_RELEASE_TAG" \
          --repo 66HEX/frame \
          --pattern latest.json \
          --dir target/release-files
        echo '__TAURI_BRIDGE_LATEST_JSON_SHA256__  target/release-files/latest.json' | sha256sum --check --strict
    - name: release::generate_update_manifest
      run: |
        cargo xtask update-manifest \
          --version "${{ needs.prepare_release.outputs.version }}" \
          --release-tag "${{ needs.prepare_release.outputs.tag }}" \
          --artifact target/release-artifacts/Frame-aarch64.app.zip:macos-aarch64:macos_app_zip \
          --artifact target/release-artifacts/Frame-x86_64.app.zip:macos-x86_64:macos_app_zip \
          --artifact target/release-artifacts/Frame-x86_64.exe:windows-x86_64:windows_inno \
          --artifact target/release-artifacts/frame-linux-x86_64.tar.gz:linux-x86_64:linux_managed_tar \
          --artifact target/release-artifacts/frame-linux-aarch64.tar.gz:linux-aarch64:linux_managed_tar \
          --release-notes-markdown "$(< target/release-files/release-notes.md)" \
          --out target/release-files/update-manifest.json
    - name: security::generate_cyclonedx_sbom
      run: |
        mkdir -p target/tools
        curl --fail --location --retry 3 --proto '=https' --tlsv1.2 \
          --output target/tools/cargo-cyclonedx.tar.xz \
          https://github.com/CycloneDX/cyclonedx-rust-cargo/releases/download/cargo-cyclonedx-__CARGO_CYCLONEDX_VERSION__/cargo-cyclonedx-x86_64-unknown-linux-musl.tar.xz
        echo '__CARGO_CYCLONEDX_LINUX_X86_64_SHA256__  target/tools/cargo-cyclonedx.tar.xz' | sha256sum --check --strict
        tar --extract --xz --file target/tools/cargo-cyclonedx.tar.xz --directory target/tools \
          --strip-components=1 cargo-cyclonedx-x86_64-unknown-linux-musl/cargo-cyclonedx
        PATH="$PWD/target/tools:$PATH" cargo cyclonedx \
          --manifest-path frame-app/Cargo.toml \
          --format json \
          --target all \
          --override-filename Frame.cdx \
          --spec-version 1.5
        cp frame-app/Frame.cdx.json target/release-files/Frame.cdx.json
    - name: release::build_isolated_manifest_signer
      run: cargo build --manifest-path tooling/manifest-signer/Cargo.toml --release --locked
    - name: release::upload_unsigned_metadata
      uses: actions/upload-artifact@v4
      with:
        name: unsigned-release-metadata
        path: target/release-files
        if-no-files-found: error
        retention-days: 3
    - name: release::upload_manifest_signer
      uses: actions/upload-artifact@v4
      with:
        name: manifest-signer
        path: target/release/frame-manifest-signer
        if-no-files-found: error
        retention-days: 3
    timeout-minutes: 90

  sign_release_metadata:
    runs-on: ubuntu-22.04
    needs:
      - prepare_release
      - generate_release_metadata
    environment: production-release
    steps:
    - name: release::download_unsigned_metadata
      uses: actions/download-artifact@v4
      with:
        name: unsigned-release-metadata
        path: target/release-files
    - name: release::download_manifest_signer
      uses: actions/download-artifact@v4
      with:
        name: manifest-signer
        path: target/signer
    - name: release::sign_update_manifest
      env:
        FRAME_UPDATE_SIGNING_KEY: ${{ secrets.FRAME_UPDATE_SIGNING_KEY }}
        FRAME_UPDATE_PUBLIC_KEY: ${{ vars.FRAME_UPDATE_PUBLIC_KEY }}
      shell: bash
      run: |
        set -euo pipefail
        test -n "$FRAME_UPDATE_SIGNING_KEY"
        chmod +x target/signer/frame-manifest-signer
        target/signer/frame-manifest-signer \
          --manifest target/release-files/update-manifest.json \
          --out target/release-files/update-manifest.json.sig
    - name: release::upload_manifest_signature
      uses: actions/upload-artifact@v4
      with:
        name: signed-update-manifest
        path: target/release-files/update-manifest.json.sig
        if-no-files-found: error
        retention-days: 3
    timeout-minutes: 10

  assemble_release:
    runs-on: ubuntu-22.04
    needs:
      - prepare_release
      - build_linux_x86_64
      - build_linux_aarch64
      - package_macos_x86_64
      - package_macos_aarch64
      - package_windows_x86_64
      - generate_release_metadata
      - sign_release_metadata
    permissions:
      contents: read
      id-token: write
      attestations: write
    steps:
    - name: release::download_build_artifacts
      uses: actions/download-artifact@v4
      with:
        pattern: release-asset-*
        path: target/release-package
        merge-multiple: true
    - name: release::download_unsigned_metadata
      uses: actions/download-artifact@v4
      with:
        name: unsigned-release-metadata
        path: target/metadata
    - name: release::download_manifest_signature
      uses: actions/download-artifact@v4
      with:
        name: signed-update-manifest
        path: target/signature
    - name: release::assemble_exact_asset_set
      env:
        VERSION: ${{ needs.prepare_release.outputs.version }}
      shell: bash
      run: |
        set -euo pipefail
        cp target/metadata/Frame.cdx.json target/release-package/
        cp target/metadata/latest.json target/release-package/
        cp target/metadata/update-manifest.json target/release-package/
        cp target/metadata/frame-"$VERSION"-source.tar.gz target/release-package/
        cp target/metadata/frame-"$VERSION"-cargo-vendor.tar.gz target/release-package/
        cp target/signature/update-manifest.json.sig target/release-package/
        cp target/metadata/release-notes.md target/release-package/

        expected=(
          Frame-aarch64.AppImage
          Frame-aarch64.AppImage.zsync
          Frame-aarch64.app.zip
          Frame-aarch64.dmg
          Frame-x86_64.AppImage
          Frame-x86_64.AppImage.zsync
          Frame-x86_64.app.zip
          Frame-x86_64.dmg
          Frame-x86_64.exe
          Frame.cdx.json
          frame-linux-aarch64.tar.gz
          frame-linux-x86_64.tar.gz
          frame-"$VERSION"-cargo-vendor.tar.gz
          frame-"$VERSION"-source.tar.gz
          latest.json
          release-notes.md
          update-manifest.json
          update-manifest.json.sig
        )
        mapfile -t actual < <(find target/release-package -maxdepth 1 -type f -printf '%f\n' | LC_ALL=C sort)
        mapfile -t wanted < <(printf '%s\n' "${expected[@]}" | LC_ALL=C sort)
        diff <(printf '%s\n' "${wanted[@]}") <(printf '%s\n' "${actual[@]}")

        (
          cd target/release-package
          for asset in "${wanted[@]}"; do
            if [[ "$asset" != release-notes.md ]]; then
              sha256sum "$asset"
            fi
          done > SHA256SUMS
        )
        (cd target/release-package && sha256sum --check --strict SHA256SUMS)
    - name: security::attest_release_assets
      uses: actions/attest-build-provenance@v4.1.1
      with:
        subject-checksums: target/release-package/SHA256SUMS
    - name: release::upload_complete_release_package
      uses: actions/upload-artifact@v4
      with:
        name: complete-release-package
        path: target/release-package
        if-no-files-found: error
        retention-days: 3
    timeout-minutes: 20

  publish_release:
    runs-on: ubuntu-22.04
    needs:
      - prepare_release
      - assemble_release
    environment: production-release
    permissions:
      contents: write
    env:
      COMMIT_SHA: ${{ needs.prepare_release.outputs.commit_sha }}
      TAG: ${{ needs.prepare_release.outputs.tag }}
      TAG_OBJECT_SHA: ${{ needs.prepare_release.outputs.tag_object_sha }}
      VERSION: ${{ needs.prepare_release.outputs.version }}
    steps:
    - name: release::download_complete_release_package
      uses: actions/download-artifact@v4
      with:
        name: complete-release-package
        path: target/release-package
    - name: release::create_verified_draft_then_publish
      env:
        GH_TOKEN: ${{ github.token }}
      shell: bash
      run: |
        set -euo pipefail
        cd target/release-package
        sha256sum --check --strict SHA256SUMS
        mapfile -t checksummed < <(awk '{print $2}' SHA256SUMS | LC_ALL=C sort)
        mapfile -t packaged < <(find . -maxdepth 1 -type f ! -name release-notes.md ! -name SHA256SUMS -printf '%f\n' | LC_ALL=C sort)
        diff <(printf '%s\n' "${checksummed[@]}") <(printf '%s\n' "${packaged[@]}")

        ref_json="$(gh api "repos/$GITHUB_REPOSITORY/git/ref/tags/$TAG")"
        test "$(jq -r '.object.type' <<<"$ref_json")" = tag
        test "$(jq -r '.object.sha' <<<"$ref_json")" = "$TAG_OBJECT_SHA"
        tag_json="$(gh api "repos/$GITHUB_REPOSITORY/git/tags/$TAG_OBJECT_SHA")"
        test "$(jq -r '.verification.verified' <<<"$tag_json")" = true
        test "$(jq -r '.object.type' <<<"$tag_json")" = commit
        test "$(jq -r '.object.sha' <<<"$tag_json")" = "$COMMIT_SHA"
        comparison="$(gh api "repos/$GITHUB_REPOSITORY/compare/$COMMIT_SHA...master")"
        comparison_status="$(jq -r '.status' <<<"$comparison")"
        if [[ "$comparison_status" != ahead && "$comparison_status" != identical ]]; then
          echo "::error::Verified release commit is no longer an ancestor of master." >&2
          exit 1
        fi
        if gh release view "$TAG" --repo "$GITHUB_REPOSITORY" >/dev/null 2>&1; then
          echo "::error::Release $TAG already exists; refusing to overwrite it." >&2
          exit 1
        fi
        mapfile -t assets < <(find . -maxdepth 1 -type f ! -name release-notes.md -printf '%f\n' | LC_ALL=C sort)
        gh release create "$TAG" "${assets[@]}" \
          --repo "$GITHUB_REPOSITORY" \
          --target "$COMMIT_SHA" \
          --verify-tag \
          --draft \
          --title "Frame $VERSION" \
          --notes-file release-notes.md

        release_id="$(gh api --paginate "repos/$GITHUB_REPOSITORY/releases?per_page=100" --jq ".[] | select(.tag_name == \"$TAG\") | .id" | head -n1)"
        test -n "$release_id"
        release_json="$(gh api "repos/$GITHUB_REPOSITORY/releases/$release_id")"
        test "$(jq -r '.draft' <<<"$release_json")" = true
        mapfile -t remote_assets < <(jq -r '.assets[].name' <<<"$release_json" | LC_ALL=C sort)
        diff <(printf '%s\n' "${assets[@]}") <(printf '%s\n' "${remote_assets[@]}")
        for asset in "${assets[@]}"; do
          local_digest="sha256:$(sha256sum "$asset" | awk '{print $1}')"
          remote_digest="$(jq -r --arg name "$asset" '.assets[] | select(.name == $name) | .digest' <<<"$release_json")"
          if [[ "$remote_digest" != "$local_digest" ]]; then
            echo "::error::Uploaded digest mismatch for $asset: $remote_digest != $local_digest" >&2
            exit 1
          fi
        done
        gh api --method PATCH "repos/$GITHUB_REPOSITORY/releases/$release_id" -F draft=false >/dev/null
    timeout-minutes: 30

  update_homebrew_tap:
    runs-on: ubuntu-22.04
    needs:
      - prepare_release
      - publish_release
    environment: production-distribution
    steps:
    - name: release::download_homebrew_assets
      id: hashes
      env:
        GH_TOKEN: ${{ github.token }}
        VERSION: ${{ needs.prepare_release.outputs.tag }}
      shell: bash
      run: |
        mkdir -p target/homebrew
        gh release download "$VERSION" --repo 66HEX/frame --pattern Frame-aarch64.dmg --dir target/homebrew
        gh release download "$VERSION" --repo 66HEX/frame --pattern Frame-x86_64.dmg --dir target/homebrew
        gh release download "$VERSION" --repo 66HEX/frame --pattern "Frame-aarch64.AppImage" --dir target/homebrew
        gh release download "$VERSION" --repo 66HEX/frame --pattern "Frame-x86_64.AppImage" --dir target/homebrew
        gh release download "$VERSION" --repo 66HEX/frame --pattern SHA256SUMS --dir target/homebrew
        (cd target/homebrew && sha256sum --check --strict --ignore-missing SHA256SUMS)
        {
          echo "HASH_ARM=$(sha256sum target/homebrew/Frame-aarch64.dmg | awk '{print $1}')"
          echo "HASH_INTEL=$(sha256sum target/homebrew/Frame-x86_64.dmg | awk '{print $1}')"
          echo "HASH_ARM_LINUX=$(sha256sum target/homebrew/Frame-aarch64.AppImage | awk '{print $1}')"
          echo "HASH_INTEL_LINUX=$(sha256sum target/homebrew/Frame-x86_64.AppImage | awk '{print $1}')"
        } >> "$GITHUB_OUTPUT"
    - name: release::checkout_tap
      uses: actions/checkout@v4
      with:
        repository: 66HEX/homebrew-frame
        token: ${{ secrets.TAP_GITHUB_TOKEN }}
        path: tap
    - name: release::update_cask
      working-directory: tap
      env:
        VERSION: ${{ needs.prepare_release.outputs.tag }}
        HASH_ARM: ${{ steps.hashes.outputs.HASH_ARM }}
        HASH_INTEL: ${{ steps.hashes.outputs.HASH_INTEL }}
        HASH_ARM_LINUX: ${{ steps.hashes.outputs.HASH_ARM_LINUX }}
        HASH_INTEL_LINUX: ${{ steps.hashes.outputs.HASH_INTEL_LINUX }}
        GH_TOKEN: ${{ secrets.TAP_GITHUB_TOKEN }}
      shell: bash
      run: |
        mkdir -p Casks
        cat <<EOF > Casks/frame.rb
        cask "frame" do
          arch arm: "aarch64", intel: "x86_64"
          os macos: "dmg", linux: "AppImage"

          version "$VERSION"
          sha256 arm:          "$HASH_ARM",
                 intel:        "$HASH_INTEL",
                 arm64_linux:  "$HASH_ARM_LINUX",
                 x86_64_linux: "$HASH_INTEL_LINUX"

          on_macos do
            auto_updates true

            app "Frame.app"

            postflight_steps do
              run "/usr/bin/xattr",
                  args: ["-rd", "com.apple.quarantine", "{{appdir}}/Frame.app"]
            end

            zap trash: [
              "~/Library/Application Support/com.66hex.frame",
              "~/Library/Caches/com.66hex.frame",
              "~/Library/Preferences/com.66hex.frame.plist",
              "~/Library/Saved Application State/com.66hex.frame.savedState",
            ]
          end

          on_linux do
            app_image "Frame-#{arch}.AppImage", target: "Frame.AppImage"

            zap trash: [
              "~/.cache/frame",
              "~/.config/frame",
            ]
          end

          url "https://github.com/66HEX/frame/releases/download/#{version}/Frame-#{arch}.#{os}"
          name "Frame"
          desc "High-performance media conversion utility"
          homepage "https://github.com/66HEX/frame"
        end
        EOF

        git config user.name "github-actions[bot]"
        git config user.email "github-actions[bot]@users.noreply.github.com"
        git add Casks/frame.rb
        if git diff --staged --quiet; then
          echo "No Homebrew cask changes to publish."
        else
          git commit -m "Update Frame to $VERSION"
          gh auth setup-git
          git push
        fi
    timeout-minutes: 20

  update_flathub:
    runs-on: ubuntu-22.04
    needs:
      - prepare_release
      - publish_release
    environment: production-distribution
    env:
      FLATHUB_REPOSITORY: flathub/io.github._66HEX.Frame
    steps:
    - name: release::check_flathub_token
      id: flathub_token
      env:
        FLATHUB_GITHUB_TOKEN: ${{ secrets.FLATHUB_GITHUB_TOKEN }}
      shell: bash
      run: |
        if [[ -z "$FLATHUB_GITHUB_TOKEN" ]]; then
          echo "::notice::FLATHUB_GITHUB_TOKEN is not configured; skipping Flathub manifest update."
          echo "configured=false" >> "$GITHUB_OUTPUT"
        else
          echo "configured=true" >> "$GITHUB_OUTPUT"
        fi
    - name: steps::checkout_repo
      if: steps.flathub_token.outputs.configured == 'true'
      uses: actions/checkout@v4
      with:
        ref: ${{ needs.prepare_release.outputs.commit_sha }}
    - name: steps::setup_rust
      if: steps.flathub_token.outputs.configured == 'true'
      uses: dtolnay/rust-toolchain@stable
    - name: release::download_flathub_sources
      if: steps.flathub_token.outputs.configured == 'true'
      id: flathub_sources
      env:
        GH_TOKEN: ${{ github.token }}
      shell: bash
      run: |
        mkdir -p target/flathub-download
        tag="${{ needs.prepare_release.outputs.tag }}"
        gh release download "$tag" --repo 66HEX/frame --pattern "frame-$tag-source.tar.gz" --dir target/flathub-download
        gh release download "$tag" --repo 66HEX/frame --pattern "frame-$tag-cargo-vendor.tar.gz" --dir target/flathub-download
        gh release download "$tag" --repo 66HEX/frame --pattern SHA256SUMS --dir target/flathub-download
        (cd target/flathub-download && sha256sum --check --strict --ignore-missing SHA256SUMS)
        source_archive="target/flathub-download/frame-$tag-source.tar.gz"
        vendor_archive="target/flathub-download/frame-$tag-cargo-vendor.tar.gz"
        source_sha256="$(sha256sum "$source_archive" | awk '{print $1}')"
        vendor_sha256="$(sha256sum "$vendor_archive" | awk '{print $1}')"
        echo "SOURCE_SHA256=$source_sha256" >> "$GITHUB_OUTPUT"
        echo "VENDOR_SHA256=$vendor_sha256" >> "$GITHUB_OUTPUT"
    - name: release::render_flathub_manifest
      if: steps.flathub_token.outputs.configured == 'true'
      run: |
        tag="${{ needs.prepare_release.outputs.tag }}"
        cargo xtask flathub-manifest \
          --version "$tag" \
          --source-url "https://github.com/66HEX/frame/releases/download/$tag/frame-$tag-source.tar.gz" \
          --source-sha256 "${{ steps.flathub_sources.outputs.SOURCE_SHA256 }}" \
          --vendor-url "https://github.com/66HEX/frame/releases/download/$tag/frame-$tag-cargo-vendor.tar.gz" \
          --vendor-sha256 "${{ steps.flathub_sources.outputs.VENDOR_SHA256 }}" \
          --out target/flathub/repo
    - name: release::checkout_flathub
      if: steps.flathub_token.outputs.configured == 'true'
      uses: actions/checkout@v4
      with:
        repository: ${{ env.FLATHUB_REPOSITORY }}
        token: ${{ secrets.FLATHUB_GITHUB_TOKEN }}
        path: flathub
    - name: release::publish_flathub_pr
      if: steps.flathub_token.outputs.configured == 'true'
      working-directory: flathub
      env:
        GH_TOKEN: ${{ secrets.FLATHUB_GITHUB_TOKEN }}
        VERSION: ${{ needs.prepare_release.outputs.tag }}
      shell: bash
      run: |
        branch="frame-$VERSION"
        git checkout -B "$branch"
        cp ../target/flathub/repo/io.github._66HEX.Frame.yml .
        git config user.name "github-actions[bot]"
        git config user.email "github-actions[bot]@users.noreply.github.com"
        git add io.github._66HEX.Frame.yml
        if git diff --staged --quiet; then
          echo "No Flathub manifest changes to publish."
          exit 0
        fi
        git commit -m "Update Frame to $VERSION"
        gh auth setup-git
        git push --force-with-lease origin "$branch"
        if gh pr view "$branch" --repo "$FLATHUB_REPOSITORY" >/dev/null 2>&1; then
          gh pr edit "$branch" \
            --repo "$FLATHUB_REPOSITORY" \
            --title "Update Frame to $VERSION" \
            --body "Updates Frame to $VERSION using the GitHub release source and cargo vendor archives."
        else
          gh pr create \
            --repo "$FLATHUB_REPOSITORY" \
            --base master \
            --head "$branch" \
            --title "Update Frame to $VERSION" \
            --body "Updates Frame to $VERSION using the GitHub release source and cargo vendor archives."
        fi
    timeout-minutes: 20

  __NIXPKGS_JOBS__


  publish_winget:
    runs-on: ubuntu-22.04
    needs:
      - prepare_release
      - publish_release
    environment: production-distribution
    env:
      KOMAC_FORK_OWNER: 66HEX
      VERSION: ${{ needs.prepare_release.outputs.tag }}
    steps:
    - name: release::install_verified_komac
      shell: bash
      run: |
        set -euo pipefail
        archive="komac-__KOMAC_VERSION__-x86_64-unknown-linux-gnu.tar.gz"
        curl --fail --location --proto '=https' --tlsv1.2 \
          --output "/tmp/$archive" \
          "https://github.com/russellbanks/Komac/releases/download/v__KOMAC_VERSION__/$archive"
        echo '__KOMAC_LINUX_X86_64_SHA256__  /tmp/'"$archive" | sha256sum --check --strict
        tar --extract --gzip --file "/tmp/$archive" --directory /tmp komac
        install -m 0755 /tmp/komac /usr/local/bin/komac
    - name: release::publish_winget
      env:
        GITHUB_TOKEN: ${{ secrets.WINGET_ACC_TOKEN }}
      shell: bash
      run: |
        set -euo pipefail
        test -n "$GITHUB_TOKEN"
        komac update 66HEX.Frame \
          --version "$VERSION" \
          --urls "https://github.com/66HEX/frame/releases/download/$VERSION/Frame-x86_64.exe" \
          --submit
    timeout-minutes: 30
"#
    .replace(
        "  __NIXPKGS_JOBS__\n",
        &nixpkgs_release_jobs(
            Some("[prepare_release, publish_release]"),
            "${{ needs.prepare_release.outputs.tag }}",
        ),
    );
    render_workflow(&workflow)
}

#[expect(
    clippy::too_many_lines,
    reason = "The generated GitHub Actions jobs are kept as one raw template for easier diffing against YAML output."
)]
fn nixpkgs_release_jobs(prepare_needs: Option<&str>, version_expression: &str) -> String {
    let prepare_needs = prepare_needs
        .map(|needs| format!("    needs: {needs}\n"))
        .unwrap_or_default();
    let mut jobs = r#"  prepare_nixpkgs:
    runs-on: ubuntu-22.04
    needs: publish_release
    environment: production-distribution
    outputs:
      branch: ${{ steps.nixpkgs.outputs.branch }}
      commit_subject: ${{ steps.nixpkgs.outputs.commit_subject }}
      should_publish: ${{ steps.nixpkgs.outputs.should_publish }}
    env:
      NIXPKGS_FORK: 66HEX/nixpkgs
      NIXPKGS_UPSTREAM: NixOS/nixpkgs
      NIXPKGS_PACKAGE: frame-media-converter
      VERSION: __NIXPKGS_VERSION__
    steps:
    - name: release::check_nixpkgs_token
      id: token
      env:
        NIXPKGS_GITHUB_TOKEN: ${{ secrets.NIXPKGS_GITHUB_TOKEN }}
      shell: bash
      run: |
        if [[ -z "$NIXPKGS_GITHUB_TOKEN" ]]; then
          echo "::notice::NIXPKGS_GITHUB_TOKEN is not configured; skipping nixpkgs PR."
          echo "configured=false" >> "$GITHUB_OUTPUT"
        else
          echo "configured=true" >> "$GITHUB_OUTPUT"
        fi
    - name: steps::install_nix
      if: steps.token.outputs.configured == 'true'
      uses: cachix/install-nix-action@v31
      with:
        install_url: https://releases.nixos.org/nix/nix-__NIX_VERSION__/install
        extra_nix_config: |
          sandbox = true
    - name: release::checkout_nixpkgs
      if: steps.token.outputs.configured == 'true'
      uses: actions/checkout@v4
      with:
        repository: ${{ env.NIXPKGS_FORK }}
        token: ${{ secrets.NIXPKGS_GITHUB_TOKEN }}
        path: nixpkgs
        fetch-depth: 0
    - name: release::prepare_nixpkgs_branch
      id: nixpkgs
      if: steps.token.outputs.configured == 'true'
      working-directory: nixpkgs
      env:
        GH_TOKEN: ${{ secrets.NIXPKGS_GITHUB_TOKEN }}
      shell: bash
      run: |
        set -euo pipefail

        package_path="pkgs/by-name/fr/frame-media-converter/package.nix"
        branch="frame-media-converter-$VERSION"
        commit_subject="frame-media-converter: init at $VERSION"
        echo "branch=$branch" >> "$GITHUB_OUTPUT"

        git remote add upstream "https://github.com/$NIXPKGS_UPSTREAM.git"
        git fetch upstream master
        git checkout -B "$branch" upstream/master

        if ! grep -q '_66HEX = {' maintainers/maintainer-list.nix; then
          python3 - <<'PY'
        from pathlib import Path
        import re
        import sys

        path = Path("maintainers/maintainer-list.nix")
        text = path.read_text()
        entry = '''  _66HEX = {
            name = "Marek Jóźwiak";
            github = "66HEX";
            githubId = 168720167;
          };
        '''

        for match in re.finditer(r"^  ([A-Za-z0-9_]+) = \{\n", text, re.MULTILINE):
            if match.group(1) > "_66HEX":
                path.write_text(text[:match.start()] + entry + text[match.start():])
                break
        else:
            print("Could not find alphabetical insertion point for _66HEX.", file=sys.stderr)
            sys.exit(1)
        PY
        fi
        if ! grep -q '_66HEX = {' maintainers/maintainer-list.nix; then
          echo "::error::Could not insert _66HEX into maintainer-list.nix." >&2
          exit 1
        fi

        if [[ -f "$package_path" ]]; then
          commit_subject="frame-media-converter: update to $VERSION"
          perl -0pi -e 's/version = "[^"]+";/version = "$ENV{VERSION}";/' "$package_path"
          perl -0pi -e 's/hash = "[^"]+";/hash = lib.fakeHash;/' "$package_path"
          perl -0pi -e 's/cargoHash = "[^"]+";/cargoHash = lib.fakeHash;/' "$package_path"
          # Preserve downstream changes, including nixfmt's shared cargoFlags list.
          perl -0pi -e 's/(cargo(?:Build|Test)?Flags\s*=\s*\[[^\]]*?"frame-app")(?![^\]]*"frame-media")/$1 "--package" "frame-media"/gs' "$package_path"
          perl -0pi -e 's/(\bbuildInputs\s*=\s*\[)(?![^\]]*\bffmpeg\b)/$1 ffmpeg/gs' "$package_path"
          perl -0pi -e 's/(\bbuildInputs\s*=\s*\[[^\]]*?)(?<!\()\bffmpeg\b(?!\.override)/$1(ffmpeg.override { withJxl = true; })/s' "$package_path"
          sed -i '/--prefix PATH : [$]{lib.makeBinPath \[ ffmpeg \]}/d; /--set FRAME_USE_SYSTEM_MEDIA_TOOLS 1/d' "$package_path"
          grep -q '"frame-media"' "$package_path"
        else
          mkdir -p "$(dirname "$package_path")"
          cat > "$package_path" <<'EOF'
        {
          lib,
          fetchFromGitHub,
          rustPlatform,
          pkg-config,
          makeWrapper,
          alsa-lib,
          ffmpeg,
          fontconfig,
          freetype,
          libdrm,
          libGL,
          libx11,
          libxcb,
          libxkbcommon,
          wayland,
        }:

        rustPlatform.buildRustPackage (finalAttrs: {
          pname = "frame-media-converter";
          version = "@VERSION@";

          __structuredAttrs = true;

          src = fetchFromGitHub {
            owner = "66HEX";
            repo = "frame";
            tag = finalAttrs.version;
            hash = lib.fakeHash;
          };

          cargoHash = lib.fakeHash;
          cargoBuildFlags = [ "--package" "frame-app" "--package" "frame-media" ];
          cargoTestFlags = [ "--package" "frame-app" "--package" "frame-media" ];

          nativeBuildInputs = [
            makeWrapper
            pkg-config
          ];

          buildInputs = [
            (ffmpeg.override { withJxl = true; })
            alsa-lib
            fontconfig
            freetype
            libdrm
            libGL
            libx11
            libxcb
            libxkbcommon
            wayland
          ];

          postInstall = ''
            install -Dm444 frame-app/resources/frame.desktop.in \
              $out/share/applications/frame.desktop
            substituteInPlace $out/share/applications/frame.desktop \
              --replace-fail '$APP_NAME' Frame \
              --replace-fail '$APP_CLI' frame \
              --replace-fail '$APP_ICON' frame

            install -Dm444 frame-app/resources/app-icons/32x32.png \
              $out/share/icons/hicolor/32x32/apps/frame.png
            install -Dm444 frame-app/resources/app-icons/64x64.png \
              $out/share/icons/hicolor/64x64/apps/frame.png
            install -Dm444 frame-app/resources/app-icons/128x128.png \
              $out/share/icons/hicolor/128x128/apps/frame.png
            install -Dm444 frame-app/resources/app-icons/128x128@2x.png \
              $out/share/icons/hicolor/256x256/apps/frame.png
            install -Dm444 frame-app/resources/app-icons/icon.png \
              $out/share/icons/hicolor/512x512/apps/frame.png
          '';

          postFixup = ''
            wrapProgram $out/bin/frame \
              --set FRAME_UPDATE_EXPLANATION \
                'This Nixpkgs build is managed by Nix. Install updates through your Nix profile, flake, or NixOS configuration.'
          '';

          meta = {
            description = "Native desktop interface for FFmpeg media conversion";
            homepage = "https://github.com/66HEX/frame";
            changelog = "https://github.com/66HEX/frame/blob/${finalAttrs.version}/CHANGELOG.md";
            license = lib.licenses.gpl3Plus;
            mainProgram = "frame";
            maintainers = [ lib.maintainers._66HEX ];
            platforms = [
              "x86_64-linux"
              "aarch64-linux"
            ];
          };
        })
        EOF
          perl -0pi -e 's/\@VERSION\@/$ENV{VERSION}/g' "$package_path"
        fi

        build_and_capture_hash() {
          local log_file="$1"
          set +e
          nix-build -A "$NIXPKGS_PACKAGE" 2>&1 | tee "$log_file"
          local status="${PIPESTATUS[0]}"
          set -e
          return "$status"
        }

        extract_got_hash() {
          awk '/got:[[:space:]]+sha256-/ { print $2 }' "$1" | tail -n1
        }

        if build_and_capture_hash source-hash.log; then
          echo "::error::Source hash was unexpectedly already valid." >&2
          exit 1
        fi
        src_hash="$(extract_got_hash source-hash.log)"
        if [[ -z "$src_hash" ]]; then
          echo "::error::Could not determine nixpkgs source hash." >&2
          exit 1
        fi
        export SRC_HASH="$src_hash"
        perl -0pi -e 's/hash = lib\.fakeHash;/hash = "$ENV{SRC_HASH}";/' "$package_path"

        if build_and_capture_hash cargo-hash.log; then
          echo "::error::Cargo hash was unexpectedly already valid." >&2
          exit 1
        fi
        cargo_hash="$(extract_got_hash cargo-hash.log)"
        if [[ -z "$cargo_hash" ]]; then
          echo "::error::Could not determine nixpkgs cargo hash." >&2
          exit 1
        fi
        export CARGO_HASH="$cargo_hash"
        perl -0pi -e 's/cargoHash = lib\.fakeHash;/cargoHash = "$ENV{CARGO_HASH}";/' "$package_path"

        nix-build -A "$NIXPKGS_PACKAGE"
        nix-shell -I nixpkgs="$PWD" -p nixfmt-rfc-style --run "nixfmt $package_path maintainers/maintainer-list.nix"
        nix-build -A "$NIXPKGS_PACKAGE"
        source_dir="$(nix-build --no-out-link -A "$NIXPKGS_PACKAGE.src")"
        media_libs="$(nix-build --no-out-link -E 'let pkgs = import ./. {}; in (pkgs.ffmpeg.override { withJxl = true; }).lib')"
        python3 "$source_dir/script/media-worker.py" verify --target x86_64-unknown-linux-gnu \
          --package-root result --bin-dir result/bin --lib-dir "$media_libs/lib"
        nix-build lib/tests/maintainers.nix

        git config user.name "github-actions[bot]"
        git config user.email "github-actions[bot]@users.noreply.github.com"
        git add "$package_path" maintainers/maintainer-list.nix
        if git diff --staged --quiet; then
          echo "No nixpkgs changes to publish."
          echo "should_publish=false" >> "$GITHUB_OUTPUT"
          exit 0
        fi
        git commit -m "$commit_subject"
        gh auth setup-git
        git push --force-with-lease origin "$branch"
        echo "commit_subject=$commit_subject" >> "$GITHUB_OUTPUT"
        echo "should_publish=true" >> "$GITHUB_OUTPUT"
    timeout-minutes: 90

  validate_nixpkgs_aarch64:
    runs-on: ubuntu-22.04-arm
    needs: prepare_nixpkgs
    if: needs.prepare_nixpkgs.outputs.should_publish == 'true'
    env:
      NIXPKGS_FORK: 66HEX/nixpkgs
      NIXPKGS_PACKAGE: frame-media-converter
    steps:
    - name: steps::install_nix
      uses: cachix/install-nix-action@v31
      with:
        install_url: https://releases.nixos.org/nix/nix-__NIX_VERSION__/install
        extra_nix_config: |
          sandbox = true
    - name: release::checkout_nixpkgs
      uses: actions/checkout@v4
      with:
        repository: ${{ env.NIXPKGS_FORK }}
        ref: ${{ needs.prepare_nixpkgs.outputs.branch }}
        path: nixpkgs
    - name: release::build_nixpkgs_aarch64
      working-directory: nixpkgs
      run: |
        nix-build -A "$NIXPKGS_PACKAGE"
        source_dir="$(nix-build --no-out-link -A "$NIXPKGS_PACKAGE.src")"
        media_libs="$(nix-build --no-out-link -E 'let pkgs = import ./. {}; in (pkgs.ffmpeg.override { withJxl = true; }).lib')"
        python3 "$source_dir/script/media-worker.py" verify --target aarch64-unknown-linux-gnu \
          --package-root result --bin-dir result/bin --lib-dir "$media_libs/lib"
    timeout-minutes: 90

  publish_nixpkgs:
    runs-on: ubuntu-22.04
    environment: production-distribution
    needs:
      - prepare_nixpkgs
      - validate_nixpkgs_aarch64
    if: needs.prepare_nixpkgs.outputs.should_publish == 'true'
    env:
      NIXPKGS_UPSTREAM: NixOS/nixpkgs
    steps:
    - name: release::publish_nixpkgs_pr
      env:
        BRANCH: ${{ needs.prepare_nixpkgs.outputs.branch }}
        COMMIT_SUBJECT: ${{ needs.prepare_nixpkgs.outputs.commit_subject }}
        GH_TOKEN: ${{ secrets.NIXPKGS_GITHUB_TOKEN }}
      shell: bash
      run: |
        set -euo pipefail

        existing_pr="$(gh pr list \
          --repo "$NIXPKGS_UPSTREAM" \
          --head "66HEX:$BRANCH" \
          --json number \
          --jq '.[0].number')"
        if [[ -n "$existing_pr" ]]; then
          gh pr edit "$existing_pr" \
            --repo "$NIXPKGS_UPSTREAM" \
            --title "$COMMIT_SUBJECT" \
            --body "Updates Frame to ${BRANCH#frame-media-converter-} from the GitHub release tag."
        else
          gh pr create \
            --repo "$NIXPKGS_UPSTREAM" \
            --base master \
            --head "66HEX:$BRANCH" \
            --title "$COMMIT_SUBJECT" \
            --body "Updates Frame to ${BRANCH#frame-media-converter-} from the GitHub release tag."
        fi
    timeout-minutes: 10
"#
        .to_string();
    jobs = jobs.replace("    needs: publish_release\n", &prepare_needs);
    jobs.replace("__NIXPKGS_VERSION__", version_expression)
}

fn publish_nixpkgs_workflow() -> String {
    let mut workflow = r#"# Generated from xtask::workflows::publish_nixpkgs
# Rebuild with `cargo xtask workflows`.
name: publish nixpkgs
env:
  CARGO_TERM_COLOR: always
  RUST_BACKTRACE: '1'
on:
  workflow_dispatch:
    inputs:
      tag:
        description: Release tag to publish to nixpkgs, without a v prefix.
        required: true
permissions:
  contents: read
jobs:
  validate_release:
    runs-on: ubuntu-22.04
    outputs:
      tag: ${{ steps.release.outputs.tag }}
    steps:
    - name: release::validate_signed_published_tag
      id: release
      env:
        GH_TOKEN: ${{ github.token }}
        TAG: ${{ inputs.tag }}
      shell: bash
      run: |
        set -euo pipefail
        if [[ ! "$TAG" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
          echo "::error::Release tag must be stable semver without a v prefix." >&2
          exit 1
        fi
        ref_json="$(gh api "repos/$GITHUB_REPOSITORY/git/ref/tags/$TAG")"
        test "$(jq -r '.object.type' <<<"$ref_json")" = tag
        tag_json="$(gh api "repos/$GITHUB_REPOSITORY/git/tags/$(jq -r '.object.sha' <<<"$ref_json")")"
        test "$(jq -r '.verification.verified' <<<"$tag_json")" = true
        test "$(jq -r '.object.type' <<<"$tag_json")" = commit
        commit_sha="$(jq -r '.object.sha' <<<"$tag_json")"
        comparison="$(gh api "repos/$GITHUB_REPOSITORY/compare/$commit_sha...master")"
        comparison_status="$(jq -r '.status' <<<"$comparison")"
        if [[ "$comparison_status" != ahead && "$comparison_status" != identical ]]; then
          echo "::error::Release tag is not an ancestor of master." >&2
          exit 1
        fi
        release_json="$(gh api "repos/$GITHUB_REPOSITORY/releases/tags/$TAG")"
        test "$(jq -r '.draft or .prerelease' <<<"$release_json")" = false
        jq -e '[.assets[].name] | index("SHA256SUMS") != null' <<<"$release_json" >/dev/null
        echo "tag=$TAG" >> "$GITHUB_OUTPUT"
    timeout-minutes: 10
"#
    .to_string();
    workflow.push_str(&nixpkgs_release_jobs(
        Some("validate_release"),
        "${{ needs.validate_release.outputs.tag }}",
    ));
    render_workflow(&workflow)
}

fn repo_root() -> Result<PathBuf> {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest_dir
        .parent()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .ok_or(XtaskError::RepoRoot)
}

#[derive(Debug)]
enum XtaskError {
    ArchiveEntryMissing {
        expected_names: String,
    },
    CommandFailed {
        program: String,
        status: std::process::ExitStatus,
    },
    CommandSpawn {
        program: String,
        source: io::Error,
    },
    Download {
        url: String,
        source: Box<ureq::Error>,
    },
    HashMismatch {
        subject: String,
        expected: String,
        actual: String,
    },
    GeneratedWorkflowOutOfDate {
        path: String,
    },
    Help,
    Io(io::Error),
    RepoRoot,
    ThemeColorAudit {
        details: String,
    },
    Usage(String),
    Update(frame_updater::UpdateError),
    Json(serde_json::Error),
    Zip(zip::result::ZipError),
}

impl fmt::Display for XtaskError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ArchiveEntryMissing { expected_names } => {
                write!(
                    formatter,
                    "archive did not contain expected file: {expected_names}"
                )
            }
            Self::CommandFailed { program, status } => {
                write!(formatter, "`{program}` failed with status {status}")
            }
            Self::CommandSpawn { program, source } => {
                write!(formatter, "failed to run `{program}`: {source}")
            }
            Self::Download { url, source } => {
                write!(formatter, "failed to download `{url}`: {source}")
            }
            Self::HashMismatch {
                subject,
                expected,
                actual,
            } => write!(
                formatter,
                "SHA-256 mismatch for `{subject}`: expected {expected}, got {actual}"
            ),
            Self::GeneratedWorkflowOutOfDate { path } => write!(
                formatter,
                "generated workflow `{path}` is out of date; run `cargo xtask workflows`"
            ),
            Self::Help => Ok(()),
            Self::Io(error) => write!(formatter, "{error}"),
            Self::RepoRoot => write!(formatter, "failed to resolve repository root"),
            Self::ThemeColorAudit { details } => {
                write!(formatter, "theme color audit failed:\n{details}")
            }
            Self::Usage(message) => write!(formatter, "{message}"),
            Self::Update(error) => write!(formatter, "{error}"),
            Self::Json(error) => write!(formatter, "failed to process JSON: {error}"),
            Self::Zip(error) => write!(formatter, "failed to read zip archive: {error}"),
        }
    }
}

impl From<io::Error> for XtaskError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<zip::result::ZipError> for XtaskError {
    fn from(error: zip::result::ZipError) -> Self {
        Self::Zip(error)
    }
}

impl From<serde_json::Error> for XtaskError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

impl From<frame_updater::UpdateError> for XtaskError {
    fn from(error: frame_updater::UpdateError) -> Self {
        Self::Update(error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cargo_run_selects_the_desktop_app_when_qa_binary_is_present() {
        let output = Command::new(env!("CARGO"))
            .args([
                "metadata",
                "--manifest-path",
                concat!(env!("CARGO_MANIFEST_DIR"), "/../../frame-app/Cargo.toml"),
                "--format-version",
                "1",
                "--no-deps",
                "--locked",
                "--offline",
            ])
            .output()
            .expect("Cargo metadata must be available to the developer run command");
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let metadata: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let app = metadata["packages"]
            .as_array()
            .unwrap()
            .iter()
            .find(|package| package["name"] == "frame-app")
            .unwrap();
        let targets = app["targets"].as_array().unwrap();
        assert!(targets.iter().any(|target| target["name"] == "frame-qa"));
        assert_eq!(
            app["default_run"], "frame",
            "cargo xtask run must select Frame without --bin"
        );
        let selected = targets
            .iter()
            .find(|target| target["name"] == app["default_run"])
            .unwrap();
        assert_eq!(selected["kind"], serde_json::json!(["bin"]));
        assert!(selected.get("required-features").is_none());
    }

    #[test]
    fn theme_color_audit_accepts_current_source_inventory() {
        check_theme_color_literals().expect("theme color inventory should remain allowlisted");
    }

    #[test]
    fn theme_color_audit_ignores_legacy_names_in_comments_and_strings() {
        let audit = analyze_theme_color_source(
            r#"
            // BACKGROUND is only documentation.
            fn example() {
                let _label = "FRAME_BLUE";
            }
            "#,
        )
        .unwrap();

        assert!(audit.legacy_tokens.is_empty());
    }

    #[test]
    fn theme_color_audit_detects_exact_legacy_identifiers() {
        let audit = analyze_theme_color_source(
            r"
            fn example() {
                let _color = BACKGROUND;
            }
            ",
        )
        .unwrap();

        assert_eq!(
            audit.legacy_tokens,
            BTreeSet::from(["BACKGROUND".to_string()])
        );
    }

    #[test]
    fn theme_color_audit_catches_numeric_token_constructors_but_not_dynamic_colors() {
        let audit = analyze_theme_color_source(
            r"
            fn example(red: u8, green: u8, blue: u8) {
                let _hardcoded = RgbaToken::from_rgb(255, 255, 255);
                let _dynamic = RgbaToken::from_rgb(red, green, blue);
            }
            ",
        )
        .unwrap();

        assert_eq!(
            audit.color_literals,
            vec![UiColorLiteralCall {
                function: Some("example".to_string()),
                constructor: "RgbaToken::from_rgb",
                arguments: vec![255.0, 255.0, 255.0],
            }]
        );
    }

    #[test]
    fn theme_color_allowlist_requires_the_exact_function_context() {
        let audit = analyze_theme_color_source(
            r"
            fn wrong_function() {
                let _overlay = hsla(0.0, 0.0, 0.0, 0.55);
            }
            ",
        )
        .unwrap();
        let literal = audit.color_literals.first().unwrap();

        assert_eq!(
            approved_ui_color_literal_index("frame-app/src/app/preview/crop_overlay.rs", literal,),
            None
        );
    }

    #[test]
    fn setup_ffmpeg_options_parse_platform_arch_and_force() {
        let args = vec![
            "--force".to_string(),
            "--platform".to_string(),
            "darwin".to_string(),
            "--arch".to_string(),
            "aarch64".to_string(),
        ];

        let options = SetupFfmpegOptions::parse(&args).unwrap();

        assert_eq!(
            options,
            SetupFfmpegOptions {
                force: true,
                platform: Some("darwin".to_string()),
                arch: Some("aarch64".to_string()),
            }
        );
    }

    #[test]
    fn ffmpeg_target_for_maps_macos_arm64_to_darwin_runtime_names() {
        let target = ffmpeg_target_for("darwin", "arm64").unwrap();

        let FfmpegTarget::Individual { binaries, .. } = target else {
            panic!("expected individual macOS binaries");
        };

        let names = binaries
            .iter()
            .map(|entry| entry.destination_name)
            .collect::<Vec<_>>();
        assert_eq!(
            names,
            vec![
                "ffmpeg-aarch64-apple-darwin",
                "ffprobe-aarch64-apple-darwin"
            ]
        );
    }

    #[test]
    fn ffmpeg_target_for_maps_windows_x64_to_shared_archive() {
        let target = ffmpeg_target_for("win32", "x64").unwrap();

        let FfmpegTarget::SharedArchive { entries, .. } = target else {
            panic!("expected shared Windows archive");
        };

        let names = entries
            .iter()
            .map(|entry| entry.destination_name)
            .collect::<Vec<_>>();
        assert_eq!(
            names,
            vec![
                "ffmpeg-x86_64-pc-windows-msvc.exe",
                "ffprobe-x86_64-pc-windows-msvc.exe"
            ]
        );
    }

    #[test]
    fn archive_entry_name_matches_nested_zip_paths() {
        assert!(archive_entry_name_matches(
            "ffmpeg-n9.0.2-39-g7adfbe40dc-win64-gpl-9.0/bin/ffprobe.exe",
            &["ffprobe.exe"],
        ));
    }

    #[test]
    fn extract_expected_file_reads_deflated_nested_binary() {
        use std::io::Write;

        let directory = tempfile::tempdir().unwrap();
        let destination = directory.path().join("ffmpeg");
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
        archive.add_directory("release/bin/", options).unwrap();
        archive.start_file("release/bin/ffprobe", options).unwrap();
        archive.write_all(b"other binary").unwrap();
        archive.start_file("release/bin/ffmpeg", options).unwrap();
        archive.write_all(b"abc").unwrap();
        let bytes = archive.finish().unwrap().into_inner();
        let entry =
            test_ffmpeg_entry("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");

        extract_expected_file(&bytes, &entry, &destination).unwrap();

        assert_eq!(fs::read(destination).unwrap(), b"abc");
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
    }

    #[test]
    fn extract_expected_file_rejects_symlink_entry() {
        let directory = tempfile::tempdir().unwrap();
        let destination = directory.path().join("ffmpeg");
        fs::write(&destination, b"verified binary").unwrap();
        let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
        archive
            .add_symlink(
                "release/bin/ffmpeg",
                "../../../outside",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
        let bytes = archive.finish().unwrap().into_inner();
        let entry =
            test_ffmpeg_entry("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");

        let error = extract_expected_file(&bytes, &entry, &destination).unwrap_err();

        assert!(matches!(error, XtaskError::ArchiveEntryMissing { .. }));
        assert_eq!(fs::read(destination).unwrap(), b"verified binary");
    }

    #[test]
    fn windows_ffmpeg_archive_uses_retained_monthly_snapshot() {
        assert_eq!(
            WINDOWS_X86_64_ARCHIVE.url,
            "https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/autobuild-2026-10-31-12-59/ffmpeg-n9.0.2-39-g7adfbe40dc-win64-gpl-9.0.zip"
        );
    }

    #[test]
    fn verify_bytes_sha256_accepts_matching_digest() {
        let result = verify_bytes_sha256(
            b"abc",
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            "test bytes",
        );

        assert!(result.is_ok(), "unexpected error: {result:?}");
    }

    #[test]
    fn verify_bytes_sha256_rejects_mismatched_digest() {
        let error = verify_bytes_sha256(b"abc", &"0".repeat(64), "test bytes").unwrap_err();

        assert!(matches!(error, XtaskError::HashMismatch { .. }));
    }

    #[test]
    fn ffmpeg_binary_needs_download_accepts_verified_cache() {
        let directory = tempfile::tempdir().unwrap();
        let destination = directory.path().join("ffmpeg");
        fs::write(&destination, b"abc").unwrap();
        let entry =
            test_ffmpeg_entry("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");

        let needs_download = ffmpeg_binary_needs_download(&entry, &destination, false).unwrap();

        assert!(!needs_download);
    }

    #[test]
    fn ffmpeg_binary_needs_download_rejects_corrupt_cache() {
        let directory = tempfile::tempdir().unwrap();
        let destination = directory.path().join("ffmpeg");
        fs::write(&destination, b"corrupt").unwrap();
        let entry =
            test_ffmpeg_entry("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");

        let needs_download = ffmpeg_binary_needs_download(&entry, &destination, false).unwrap();

        assert!(needs_download);
    }

    #[test]
    fn write_archive_file_preserves_destination_on_hash_mismatch() {
        let directory = tempfile::tempdir().unwrap();
        let destination = directory.path().join("ffmpeg");
        fs::write(&destination, b"verified binary").unwrap();
        let mut downloaded = Cursor::new(b"corrupt binary");

        let result = write_archive_file(&mut downloaded, &destination, &"0".repeat(64), false);

        assert!(
            result.is_err() && fs::read(destination).unwrap() == b"verified binary",
            "a rejected download must not replace the existing binary"
        );
    }

    #[test]
    fn all_ffmpeg_sources_are_pinned_to_version_9_0_2() {
        let individual_archives = [
            MACOS_X86_64_BINARIES,
            MACOS_AARCH64_BINARIES,
            LINUX_X86_64_BINARIES,
            LINUX_AARCH64_BINARIES,
        ]
        .into_iter()
        .flat_map(|entries| entries.iter().filter_map(|entry| entry.archive));
        let archives = individual_archives.chain([WINDOWS_X86_64_ARCHIVE]);

        assert!(archives.into_iter().all(|archive| {
            archive.url.contains(FFMPEG_VERSION)
                && !archive.url.contains("latest")
                && is_sha256(archive.sha256)
        }));
    }

    #[test]
    fn all_ffmpeg_binaries_have_pinned_sha256() {
        let binaries = [
            MACOS_X86_64_BINARIES,
            MACOS_AARCH64_BINARIES,
            LINUX_X86_64_BINARIES,
            LINUX_AARCH64_BINARIES,
            WINDOWS_X86_64_BINARIES,
        ]
        .into_iter()
        .flatten();

        assert!(binaries.into_iter().all(|entry| is_sha256(entry.sha256)));
    }

    fn is_sha256(value: &str) -> bool {
        value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
    }

    fn test_ffmpeg_entry(sha256: &'static str) -> FfmpegBinaryEntry {
        FfmpegBinaryEntry {
            id: "ffmpeg",
            archive: None,
            expected_names: &["ffmpeg"],
            destination_name: "ffmpeg",
            sha256,
            make_executable: false,
        }
    }

    #[test]
    fn release_workflow_extracts_release_notes_from_changelog() {
        let workflow = release_workflow();

        assert!(workflow.contains("release::extract_release_notes"));
        assert!(workflow.contains("CHANGELOG.md > target/release-files/release-notes.md"));
    }

    #[test]
    fn release_workflow_uses_changelog_notes_for_update_manifest() {
        let workflow = release_workflow();

        assert!(
            workflow.contains(
                "--release-notes-markdown \"$(< target/release-files/release-notes.md)\""
            )
        );
    }

    #[test]
    fn release_workflow_uses_changelog_notes_for_github_release() {
        let workflow = release_workflow();

        assert!(workflow.contains("--notes-file release-notes.md"));
        assert!(!workflow.contains("--generate-notes"));
    }

    #[test]
    fn release_workflow_publishes_appimage_update_assets() {
        let workflow = release_workflow();

        assert!(workflow.contains("Frame-x86_64.AppImage"));
        assert!(workflow.contains("Frame-x86_64.AppImage.zsync"));
        assert!(workflow.contains("Frame-aarch64.AppImage"));
        assert!(workflow.contains("Frame-aarch64.AppImage.zsync"));
    }

    #[test]
    fn flathub_vendor_archive_keeps_xml_without_appledouble_metadata() {
        let temp = tempfile::tempdir().unwrap();
        let vendor = temp.path().join("vendor");
        fs::create_dir(&vendor).unwrap();
        let xml = vendor.join("interface.xml");
        fs::write(&xml, "<node/>").unwrap();
        fs::write(vendor.join("._other.xml"), [0xff]).unwrap();
        #[cfg(target_os = "macos")]
        assert!(
            Command::new("xattr")
                .args(["-w", "org.frame.test", "metadata"])
                .arg(&xml)
                .status()
                .unwrap()
                .success()
        );
        let archive = temp.path().join("vendor.tar.gz");
        archive_flathub_vendor(&vendor, &archive).unwrap();
        let listing = Command::new("tar")
            .arg("-tzf")
            .arg(archive)
            .output()
            .unwrap();
        assert!(listing.status.success());
        let entries = String::from_utf8(listing.stdout).unwrap();
        assert!(
            entries
                .lines()
                .any(|entry| entry.ends_with("interface.xml"))
        );
        assert!(!entries.lines().any(|entry| entry.contains("._")));
    }

    #[test]
    fn release_workflow_publishes_flathub_source_archives() {
        let workflow = release_workflow();

        assert!(workflow.contains("release::prepare_flathub_sources"));
        assert!(workflow.contains(
            "target/flathub/frame-${{ needs.prepare_release.outputs.version }}-source.tar.gz"
        ));
        assert!(workflow.contains(
            "target/flathub/frame-${{ needs.prepare_release.outputs.version }}-cargo-vendor.tar.gz"
        ));
    }

    #[test]
    fn release_workflow_updates_flathub_manifest_repository() {
        let workflow = release_workflow();

        assert!(workflow.contains("update_flathub:"));
        assert!(workflow.contains("FLATHUB_REPOSITORY: flathub/io.github._66HEX.Frame"));
        assert!(workflow.contains("cargo xtask flathub-manifest"));
        assert!(workflow.contains("FLATHUB_GITHUB_TOKEN"));
    }

    #[test]
    fn release_workflow_publishes_nixpkgs_pr_from_release_tag() {
        let workflow = release_workflow();

        assert!(workflow.contains("prepare_nixpkgs:"));
        assert!(workflow.contains("validate_nixpkgs_aarch64:"));
        assert!(workflow.contains("publish_nixpkgs:"));
        assert!(workflow.contains("needs: [prepare_release, publish_release]"));
        assert!(workflow.contains("runs-on: ubuntu-22.04-arm"));
        assert!(workflow.contains("release::build_nixpkgs_aarch64"));
        for target in ["x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu"] {
            assert!(workflow.contains(&format!("media-worker.py\" verify --target {target}")));
        }
        assert!(workflow.contains("- validate_nixpkgs_aarch64"));
        assert!(workflow.contains("NIXPKGS_GITHUB_TOKEN"));
        assert!(workflow.contains("NIXPKGS_UPSTREAM: NixOS/nixpkgs"));
        assert!(workflow.contains("NIXPKGS_PACKAGE: frame-media-converter"));
        assert!(workflow.contains("Could not find alphabetical insertion point for _66HEX."));
        assert!(workflow.contains("__structuredAttrs = true;"));
        assert!(!workflow.contains("_0x4A6F"));
        assert!(!workflow.contains("nix-build -A \"$NIXPKGS_PACKAGE\" -L"));
        assert!(workflow.contains("nix-shell -I nixpkgs=\"$PWD\""));
        assert!(workflow.contains("VERSION: ${{ needs.prepare_release.outputs.tag }}"));
        assert!(workflow.contains(r#""x86_64-linux""#));
        assert!(workflow.contains(r#""aarch64-linux""#));
        assert!(workflow.contains("gh pr create"));
        assert!(!workflow.contains("0.31.0"));
    }

    #[test]
    fn publish_nixpkgs_workflow_only_publishes_nixpkgs_from_manual_tag() {
        let workflow = publish_nixpkgs_workflow();

        assert!(workflow.contains("name: publish nixpkgs"));
        assert!(workflow.contains("workflow_dispatch:"));
        assert!(workflow.contains("description: Release tag to publish to nixpkgs"));
        assert!(workflow.contains("prepare_nixpkgs:"));
        assert!(workflow.contains("validate_nixpkgs_aarch64:"));
        assert!(workflow.contains("publish_nixpkgs:"));
        assert!(!workflow.contains("nix-build -A \"$NIXPKGS_PACKAGE\" -L"));
        assert!(workflow.contains("nix-shell -I nixpkgs=\"$PWD\""));
        assert!(!workflow.contains("needs: publish_release"));
        assert!(!workflow.contains("publish_release:"));
        assert!(!workflow.contains("publish_winget:"));
        assert!(!workflow.contains("update_homebrew_tap:"));
        assert!(!workflow.contains("update_flathub:"));
        assert!(!workflow.contains("build_linux_x86_64:"));
        assert!(!workflow.contains("build_macos_aarch64:"));
    }

    #[test]
    fn generated_workflows_pin_every_external_action_to_a_full_commit_sha() {
        for (path, workflow) in generated_workflows() {
            for line in workflow.lines() {
                let Some(reference) = line.trim().strip_prefix("uses: ") else {
                    continue;
                };
                if reference.starts_with("./") {
                    continue;
                }
                let Some((_, revision)) = reference.split_once('@') else {
                    panic!("external action in {path} has no revision: {reference}");
                };
                let revision = revision.split_whitespace().next().unwrap();
                assert!(
                    revision.len() == 40 && revision.bytes().all(|byte| byte.is_ascii_hexdigit()),
                    "external action in {path} is not pinned to a full SHA: {reference}"
                );
            }
        }
    }

    #[test]
    fn generated_workflows_disable_checkout_credentials() {
        for (path, workflow) in generated_workflows() {
            let checkout_count = workflow.matches("uses: actions/checkout@").count();
            let disabled_count = workflow.matches("persist-credentials: false").count();
            assert_eq!(
                checkout_count, disabled_count,
                "each checkout in {path} must disable persisted credentials"
            );
        }
    }

    #[test]
    fn generated_workflows_use_explicit_least_privilege_permissions() {
        for (path, workflow) in generated_workflows() {
            assert!(
                workflow.contains("permissions:\n  contents: read"),
                "{path} must default GITHUB_TOKEN to contents: read"
            );
            assert!(!workflow.contains("permissions: write-all"));
        }

        let release = release_workflow();
        assert_eq!(release.matches("  actions: read").count(), 1);
        assert_eq!(release.matches("      contents: write").count(), 1);
        assert_eq!(release.matches("      id-token: write").count(), 1);
        assert_eq!(release.matches("      attestations: write").count(), 1);
        assert!(!release.contains("      actions: write"));

        let codeql = codeql_workflow();
        assert_eq!(codeql.matches("  security-events: write").count(), 1);
    }

    #[test]
    fn generated_workflows_pin_installed_tool_versions() {
        for (path, workflow) in generated_workflows() {
            for line in workflow.lines() {
                if line.contains("cargo install ") {
                    assert!(
                        line.contains(" --version "),
                        "cargo tool in {path} has no exact version: {line}"
                    );
                }
                if line.contains("rustup toolchain install ") {
                    assert!(
                        line.contains(RUST_VERSION),
                        "Rust toolchain in {path} is not pinned: {line}"
                    );
                }
                if line.contains("choco install ") {
                    assert!(
                        line.contains(" --version "),
                        "Chocolatey tool in {path} has no exact version: {line}"
                    );
                }
            }

            let rust_install_count = workflow.matches("rustup toolchain install ").count();
            assert_eq!(
                rust_install_count,
                workflow
                    .matches(&format!("rustup default {RUST_VERSION}"))
                    .count(),
                "every Rust installation in {path} must activate the pinned toolchain"
            );
            assert_eq!(
                rust_install_count,
                workflow
                    .matches(&format!(
                        "test \"$(rustc --version | awk '{{print $2}}')\" = \"{RUST_VERSION}\""
                    ))
                    .count(),
                "every Rust installation in {path} must verify the active version"
            );
            let rust_setup_count = workflow.matches("    - name: steps::setup_rust").count();
            assert_eq!(
                rust_install_count, rust_setup_count,
                "every Rust installation in {path} must belong to a setup step"
            );
            for block in workflow
                .split("    - name: steps::setup_rust")
                .skip(1)
                .map(|remainder| remainder.split("    - name:").next().unwrap())
            {
                assert!(
                    block.contains("\n      shell: bash\n"),
                    "every Rust setup in {path} must use an explicit cross-platform shell"
                );
            }

            let nix_action_count = workflow.matches("uses: cachix/install-nix-action@").count();
            let pinned_nix_count = workflow
                .matches(&format!(
                    "install_url: https://releases.nixos.org/nix/nix-{NIX_VERSION}/install"
                ))
                .count();
            assert_eq!(
                nix_action_count, pinned_nix_count,
                "every Nix installation in {path} must use the pinned version"
            );
        }

        for workflow in [run_bundling_workflow(), release_workflow()] {
            assert!(workflow.contains(&format!(
                "/appimagetool/releases/download/{APPIMAGETOOL_VERSION}/"
            )));
            assert!(workflow.contains(APPIMAGETOOL_X86_64_SHA256));
            assert!(workflow.contains(APPIMAGETOOL_AARCH64_SHA256));
            assert!(!workflow.contains("/continuous/"));
        }
    }

    #[test]
    fn release_workflow_enforces_immutable_verified_release_pipeline() {
        let workflow = release_workflow();

        for required in [
            "release::resolve_and_verify_signed_tag",
            ".verification.verified",
            "git merge-base --is-ancestor",
            "for manifest in frame-app/Cargo.toml frame-core/Cargo.toml frame-media/Cargo.toml frame-updater/Cargo.toml",
            "$package version $version does not match signed tag $TAG",
            "actions/workflows/ci.yml/runs",
            "A manual release must be dispatched from the exact requested tag ref",
            "TAG_OBJECT_SHA",
            "Verified release commit is no longer an ancestor of master",
            "generate_release_metadata:",
            "package_macos_x86_64:",
            "package_macos_aarch64:",
            "package_windows_x86_64:",
            "sign_release_metadata:",
            "assemble_release:",
            "publish_release:",
            "Frame.cdx.json",
            "SHA256SUMS",
            "security::attest_release_assets",
            "--draft",
            ".assets[] | select(.name == $name) | .digest",
        ] {
            assert!(
                workflow.contains(required),
                "missing release guard: {required}"
            );
        }
        for forbidden in ["--clobber", "releases/download/continuous", "@stable"] {
            assert!(
                !workflow.contains(forbidden),
                "release workflow contains mutable or overwrite path: {forbidden}"
            );
        }
    }

    #[test]
    fn ci_workflow_checks_windows_release_and_background_processes() {
        let workflow = ci_workflow();
        let windows_job = workflow_job(&workflow, "cargo_check_windows");

        assert!(windows_job.contains("runs-on: windows-2022"));
        assert!(windows_job.contains("needs: changes"));
        assert!(windows_job.contains("needs.changes.outputs.native != 'true'"));
        assert!(windows_job.contains("cargo check --manifest-path frame-app/Cargo.toml --locked"));
        assert!(!windows_job.contains(
            "cargo check --manifest-path frame-app/Cargo.toml --target x86_64-pc-windows-msvc --locked"
        ));
        assert!(windows_job.contains("name: cargo check windows"));
        assert!(windows_job.contains(
            "cargo build --manifest-path frame-app/Cargo.toml --target x86_64-pc-windows-msvc --release --locked"
        ));
        assert!(windows_job.contains(
            "./script/check-windows-subsystem.ps1 -Path ./target/x86_64-pc-windows-msvc/release/frame.exe"
        ));
        assert!(windows_job.contains(
            "cargo test --manifest-path frame-app/Cargo.toml --target x86_64-pc-windows-msvc --release --config profile.release.lto=false --config profile.release.codegen-units=16 --locked --lib process_launch::windows_tests::"
        ));
    }

    #[test]
    fn add_step_condition_preserves_id_and_merges_existing_if() {
        let sample = concat!(
            "    - name: step::plain\n",
            "      run: echo hi\n",
            "    - name: step::with_id\n",
            "      id: my-id\n",
            "      uses: actions/cache/restore@v6.1.0\n",
            "    - name: step::with_if\n",
            "      id: cached\n",
            "      if: runner.os == 'macOS'\n",
            "      run: echo mac",
        );
        let conditioned = add_step_condition(sample, "needs.changes.outputs.native == 'true'");
        assert_eq!(
            conditioned,
            concat!(
                "    - name: step::plain\n",
                "      if: needs.changes.outputs.native == 'true'\n",
                "      run: echo hi\n",
                "    - name: step::with_id\n",
                "      id: my-id\n",
                "      if: needs.changes.outputs.native == 'true'\n",
                "      uses: actions/cache/restore@v6.1.0\n",
                "    - name: step::with_if\n",
                "      id: cached\n",
                "      if: (needs.changes.outputs.native == 'true') && (runner.os == 'macOS')\n",
                "      run: echo mac",
            )
        );
    }

    #[test]
    fn ci_and_release_verify_prebuilt_security_and_sbom_tools_by_sha256() {
        let ci = ci_workflow();
        assert!(!ci.contains("cargo install cargo-deny"));
        assert!(!ci.contains("cargo install cargo-audit"));
        assert!(ci.contains(&format!(
            "https://github.com/EmbarkStudios/cargo-deny/releases/download/{CARGO_DENY_VERSION}/cargo-deny-{CARGO_DENY_VERSION}-x86_64-unknown-linux-musl.tar.gz"
        )));
        assert!(ci.contains(&format!(
            "cargo-audit-x86_64-unknown-linux-musl-v{CARGO_AUDIT_VERSION}.tgz"
        )));
        assert!(ci.contains(CARGO_DENY_LINUX_X86_64_SHA256));
        assert!(ci.contains(CARGO_AUDIT_LINUX_X86_64_SHA256));

        let release = release_workflow();
        assert!(!release.contains("cargo install cargo-cyclonedx"));
        assert!(release.contains("cargo-cyclonedx-x86_64-unknown-linux-musl.tar.xz"));
        assert!(release.contains(CARGO_CYCLONEDX_LINUX_X86_64_SHA256));
    }

    #[test]
    fn macos_media_sdk_cache_keys_isolate_runner_os_major_versions() {
        for workflow in [ci_workflow(), run_bundling_workflow(), release_workflow()] {
            assert!(
                workflow.contains(
                    "libav-macos-${{ runner.arch }}-os${{ steps.sdk-cache-key.outputs.os_major }}-"
                ),
                "macOS media SDK cache key must isolate OS major version"
            );
        }
        assert!(run_bundling_workflow().contains("ci::save_sdk_cache"));
        assert!(!release_workflow().contains("actions/cache/save@"));
    }

    #[test]
    fn ci_cargo_cache_only_saves_on_master() {
        let ci = ci_workflow();
        for job_name in [
            "cargo_xtask_ci",
            "cargo_check_macos",
            "cargo_check_windows",
            "media_other_architectures",
        ] {
            let job = workflow_job(&ci, job_name);
            assert!(
                job.contains("steps::restore_cargo_cache"),
                "missing restore in {job_name}"
            );
            assert!(
                job.contains("steps::prune_cargo_cache"),
                "missing prune in {job_name}"
            );
            assert!(
                job.contains("steps::save_cargo_cache"),
                "missing save in {job_name}"
            );
            assert!(
                job.contains("github.event_name == 'push' && github.ref == 'refs/heads/master'"),
                "cargo cache save must only run on master pushes in {job_name}"
            );
            assert!(
                !job.contains("'vendor/gpui-ce/**'"),
                "{job_name} must exclude symlinked vendor/gpui-ce/tooling paths from hashFiles"
            );
            assert!(
                job.contains("'vendor/gpui-ce/crates/**'"),
                "{job_name} must hash vendor/gpui-ce/crates/**"
            );
        }
    }

    #[test]
    fn generated_workflows_have_no_malformed_github_expressions_and_gate_windows_steps() {
        for (path, workflow) in generated_workflows() {
            assert!(
                !workflow.contains("${ "),
                "found malformed single-brace GitHub expression in {path}"
            );
        }

        let ci = ci_workflow();
        let windows_job = workflow_job(&ci, "cargo_check_windows");
        for step in windows_job.split("    - name: ").skip(1) {
            if step.starts_with("ci::skip_native_notice") {
                continue;
            }
            assert!(
                step.contains("needs.changes.outputs.native == 'true'"),
                "Windows step must be gated by native change flag: {step}"
            );
        }

        let linux_job = workflow_job(&ci, "cargo_xtask_ci");
        for step in linux_job.split("    - name: ").skip(1) {
            if step.starts_with("ci::skip_native_notice")
                || step.starts_with("ci::check_workflows_only")
            {
                continue;
            }
            if step.starts_with("steps::checkout_repo")
                || step.starts_with("steps::setup_rust")
                || step.starts_with("security::validate_workflow_syntax")
            {
                assert!(
                    step.contains("needs.changes.outputs.native == 'true' || needs.changes.outputs.workflows == 'true'"),
                    "Linux setup/lint step has wrong condition: {step}"
                );
            } else {
                assert!(
                    step.contains("needs.changes.outputs.native == 'true'"),
                    "Linux native step must be gated by native change flag: {step}"
                );
            }
        }
    }

    #[test]
    fn ci_workflow_runs_real_media_conversions_on_all_platforms() {
        let workflow = ci_workflow();
        for job_name in ["cargo_xtask_ci", "cargo_check_macos", "cargo_check_windows"] {
            let job = workflow_job(&workflow, job_name);
            let setup = job.find("run: cargo xtask setup-ffmpeg").unwrap();
            let test = job
                .find("run: cargo test --locked -p frame-core --test media_integration -- --ignored --test-threads=1")
                .unwrap();
            assert!(
                setup < test,
                "{job_name} must install FFmpeg before testing"
            );
            assert!(!job.contains("continue-on-error"));
        }
    }

    #[test]
    fn diagnostic_dispatch_uses_the_native_suite_without_building_the_gui() {
        let workflow = ci_workflow();
        let job = workflow_job(&workflow, "native_media");
        for required in [
            "python script/media-worker.py setup-ci",
            "cargo test --locked --package frame-media",
            "cargo xtask setup-ffmpeg",
            "--test media_integration -- --ignored --test-threads=1",
            "DiagnosticReports/frame-media*.ips",
            "DiagnosticReports/frame-media*.crash",
        ] {
            assert!(job.contains(required), "missing {required}");
        }
        assert!(!job.contains("frame-app"));
        assert!(job.contains("runs-on: ${{ inputs.native_media_runner }}"));
    }

    #[test]
    fn dependabot_groups_the_windows_rs_dependency_family() {
        let config = include_str!("../../../.github/dependabot.yml");
        let windows_group = config
            .split_once("      windows-rs:\n")
            .unwrap()
            .1
            .split_once("      rust-patch-updates:\n")
            .unwrap()
            .0;

        for dependency in ["windows", "windows-core", "windows-numerics"] {
            assert!(windows_group.contains(&format!("          - {dependency}\n")));
        }
    }

    #[test]
    fn release_workflow_packages_unsigned_platform_artifacts_without_secrets() {
        let workflow = release_workflow();

        for (build_job, package_job) in [
            ("build_macos_x86_64", "package_macos_x86_64"),
            ("build_macos_aarch64", "package_macos_aarch64"),
            ("build_windows_x86_64", "package_windows_x86_64"),
        ] {
            let build = workflow_job(&workflow, build_job);
            assert!(build.contains("unsigned"));
            assert!(!build.contains("secrets."));
            assert!(!build.contains("environment: production-release"));

            let package = workflow_job(&workflow, package_job);
            assert!(!package.contains("environment: production-release"));
            assert!(!package.contains("secrets."));
            assert!(package.contains("outputs.unsigned_sha256"));
            assert!(!package.contains("cargo build"));
            assert!(!package.contains("cargo bundle"));
        }

        for forbidden in [
            "MACOS_SIGNING_IDENTITY",
            "MACOS_CERTIFICATES_P12",
            "MACOS_CERTIFICATES_PASSWORD",
            "APPLE_NOTARIZATION_KEY",
            "APPLE_NOTARIZATION_KEY_ID",
            "APPLE_NOTARIZATION_ISSUER_ID",
            "WINDOWS_SIGNTOOL",
            "Apple-Actions/import-codesign-certs",
            "Get-AuthenticodeSignature",
        ] {
            assert!(
                !workflow.contains(forbidden),
                "release workflow unexpectedly requires platform signing: {forbidden}"
            );
        }
    }

    fn workflow_job<'a>(workflow: &'a str, name: &str) -> &'a str {
        let marker = format!("\n  {name}:\n");
        let (_, rest) = workflow
            .split_once(&marker)
            .unwrap_or_else(|| panic!("missing workflow job {name}"));
        let mut end = rest.len();
        let mut offset = 0;
        for line in rest.split_inclusive('\n') {
            if offset > 0 {
                let bytes = line.as_bytes();
                if line == "\n" && rest[offset..].starts_with("\n  ") {
                    end = offset;
                    break;
                }
                if bytes.len() > 2 && bytes[0] == b' ' && bytes[1] == b' ' && bytes[2] != b' ' {
                    end = offset;
                    break;
                }
            }
            offset += line.len();
        }
        &rest[..end]
    }

    #[test]
    fn run_bundling_requires_a_new_labeled_event_and_protected_environment() {
        let workflow = run_bundling_workflow();

        assert!(workflow.contains("types:\n      - labeled"));
        assert!(!workflow.contains("synchronize"));
        assert_eq!(workflow.matches("environment: run-bundling").count(), 5);
        assert!(!workflow.contains("secrets."));
    }

    #[test]
    fn flathub_template_builds_the_worker_against_runtime_libraries() {
        let template = include_str!("../../../packaging/flathub/io.github._66HEX.Frame.yml.in");

        assert!(template.contains("install -Dm755 target/release/frame /app/bin/frame"));
        assert!(
            template.contains("install -Dm755 target/release/frame-media /app/bin/frame-media")
        );
        assert!(template.contains("packaging/flathub/io.github._66HEX.Frame.desktop"));
        assert!(template.contains("packaging/flathub/io.github._66HEX.Frame.metainfo.xml"));
        assert!(!template.contains("desktop-file-edit"));
        assert!(!template.contains("sed"));
        assert!(!template.contains("/app/lib/frame/frame"));
        assert!(!template.contains("export FRAME_USE_SYSTEM_MEDIA_TOOLS=1"));
        assert!(!template.contains("install -Dm644 LICENSE"));
        assert!(!template.contains("strip-components: 1"));
        assert!(!template.contains("resources/binaries"));
        assert!(!template.contains("frame-update-helper"));
        assert!(!template.contains("ffmpeg-full"));
        assert!(!template.contains("add-extensions"));
        assert!(!template.contains("--filesystem=home"));
        assert!(!template.contains("--talk-name=org.freedesktop.Notifications"));
        assert!(!template.contains("--talk-name=org.freedesktop.portal.Desktop"));
        assert!(!template.contains("--socket=session-bus"));
    }

    #[test]
    fn flathub_desktop_file_is_ready_to_install() {
        let desktop = include_str!("../../../packaging/flathub/io.github._66HEX.Frame.desktop");

        assert!(
            desktop.contains("Exec=frame")
                && desktop.contains("TryExec=frame")
                && desktop.contains("Icon=io.github._66HEX.Frame")
                && !desktop.contains("$APP_")
        );
    }

    #[test]
    fn flathub_metainfo_contains_release_metadata() {
        let metainfo =
            include_str!("../../../packaging/flathub/io.github._66HEX.Frame.metainfo.xml");

        assert!(metainfo.contains(r#"<release version="0.36.0" date="2026-12-16" />"#));
    }

    #[test]
    fn flathub_metainfo_validation_rejects_a_different_release() {
        let metainfo = r#"<release version="0.31.0" date="2026-07-11" />"#;

        let error = validate_flathub_metainfo_version(metainfo, "0.31.1").unwrap_err();

        assert!(matches!(error, XtaskError::Usage(_)));
    }

    #[test]
    fn devel_flatpak_template_uses_notification_portal_without_direct_bus_access() {
        let template =
            include_str!("../../../packaging/flatpak/io.github._66HEX.Frame.Devel.yml.in");

        assert!(!template.contains("--talk-name=org.freedesktop.Notifications"));
        assert!(!template.contains("--talk-name=org.freedesktop.portal.Desktop"));
        assert!(!template.contains("--socket=session-bus"));
    }

    #[test]
    fn run_bundling_workflow_requires_appimage_zsync_assets() {
        let workflow = run_bundling_workflow();

        assert!(workflow.contains("zsync"));
        assert!(workflow.contains("run_bundling::verify_appimage_update_information"));
        assert!(workflow.contains("--appimage-updateinformation"));
        assert!(
            workflow.contains("gh-releases-zsync|66HEX|frame|latest|Frame-x86_64.AppImage.zsync")
        );
        assert!(
            workflow.contains("gh-releases-zsync|66HEX|frame|latest|Frame-aarch64.AppImage.zsync")
        );
        assert!(workflow.contains("target/release/Frame-x86_64.AppImage.zsync"));
        assert!(workflow.contains("target/release/Frame-aarch64.AppImage.zsync"));
    }

    #[test]
    fn release_workflow_verifies_appimage_update_information() {
        let workflow = release_workflow();

        assert!(workflow.contains("release::verify_linux_x86_64_appimage_update_information"));
        assert!(workflow.contains("release::verify_linux_aarch64_appimage_update_information"));
        assert!(workflow.contains("--appimage-updateinformation"));
        assert!(
            workflow.contains("gh-releases-zsync|66HEX|frame|latest|Frame-x86_64.AppImage.zsync")
        );
        assert!(
            workflow.contains("gh-releases-zsync|66HEX|frame|latest|Frame-aarch64.AppImage.zsync")
        );
    }

    #[test]
    fn release_workflow_keeps_appimage_and_flatpak_out_of_frame_update_manifest() {
        let workflow = release_workflow();

        assert!(!workflow.contains(":linux-x86_64:linux_appimage"));
        assert!(!workflow.contains(":linux-aarch64:linux_appimage"));
        assert!(!workflow.contains(":linux-x86_64:flatpak"));
        assert!(!workflow.contains(":linux-aarch64:flatpak"));
    }

    #[test]
    fn cargo_run_env_matches_package_variables_only() {
        assert!(is_cargo_run_env("CARGO_MANIFEST_DIR"));
        assert!(is_cargo_run_env("CARGO_MANIFEST_PATH"));
        assert!(is_cargo_run_env("CARGO_PKG_NAME"));
        assert!(!is_cargo_run_env("CARGO"));
        assert!(!is_cargo_run_env("CARGO_HOME"));
        assert!(!is_cargo_run_env("CARGO_TARGET_DIR"));
    }
}
