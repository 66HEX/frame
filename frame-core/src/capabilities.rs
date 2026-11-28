use regex::Regex;

const FFMPEG_ENCODER_LIST_ARGS: [&str; 1] = ["-encoders"];
const FFMPEG_FILTER_LIST_ARGS: [&str; 1] = ["-filters"];

#[derive(serde::Serialize, Clone, Debug, Default, Eq, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "encoder availability is represented as explicit frontend feature flags"
)]
pub struct AvailableEncoders {
    pub mpeg2video: bool,
    pub mp2: bool,
    pub dvbsub: bool,
    pub pcm_bluray: bool,
    pub h264_videotoolbox: bool,
    pub h264_nvenc: bool,
    pub hevc_videotoolbox: bool,
    pub hevc_nvenc: bool,
    pub av1_nvenc: bool,
    pub h264_vaapi: bool,
    pub hevc_vaapi: bool,
    pub av1_vaapi: bool,
    pub hevc_amf: bool,
    pub libfdk_aac: bool,
    pub libmp3lame: bool,
    pub libjxl: bool,
}

#[derive(serde::Serialize, Clone, Debug, Default, Eq, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "filter availability is represented as explicit frontend feature flags"
)]
pub struct AvailableFilters {
    pub lutyuv: bool,
    pub hue: bool,
    pub colortemperature: bool,
    pub unsharp: bool,
    pub gblur: bool,
    pub hqdn3d: bool,
    pub deband: bool,
    pub vignette: bool,
    pub bwdif: bool,
    pub deshake: bool,
    pub subtitles: bool,
    pub highpass: bool,
    pub lowpass: bool,
    pub afftdn: bool,
    pub deesser: bool,
    pub bass: bool,
    pub treble: bool,
    pub acompressor: bool,
    pub loudnorm: bool,
    pub volume: bool,
    pub stereotools: bool,
    pub alimiter: bool,
    pub lut3d: bool,
    pub cas: bool,
    pub atadenoise: bool,
    pub nlmeans: bool,
    pub deblock: bool,
    pub fieldmatch: bool,
    pub decimate: bool,
    pub lenscorrection: bool,
    pub delogo: bool,
    pub setpts: bool,
    pub fade: bool,
    pub atempo: bool,
    pub afade: bool,
    pub dynaudnorm: bool,
    pub silenceremove: bool,
    pub adeclick: bool,
}

#[must_use]
pub const fn ffmpeg_encoder_list_args() -> [&'static str; 1] {
    FFMPEG_ENCODER_LIST_ARGS
}

#[must_use]
pub const fn ffmpeg_filter_list_args() -> [&'static str; 1] {
    FFMPEG_FILTER_LIST_ARGS
}

#[must_use]
pub fn parse_available_encoders(ffmpeg_encoders_stdout: impl AsRef<str>) -> AvailableEncoders {
    let stdout = ffmpeg_encoders_stdout.as_ref();

    AvailableEncoders {
        mpeg2video: encoder_list_contains(stdout, "mpeg2video"),
        mp2: encoder_list_contains(stdout, "mp2"),
        dvbsub: encoder_list_contains(stdout, "dvbsub"),
        pcm_bluray: encoder_list_contains(stdout, "pcm_bluray"),
        h264_videotoolbox: encoder_list_contains(stdout, "h264_videotoolbox"),
        h264_nvenc: encoder_list_contains(stdout, "h264_nvenc"),
        hevc_videotoolbox: encoder_list_contains(stdout, "hevc_videotoolbox"),
        hevc_nvenc: encoder_list_contains(stdout, "hevc_nvenc"),
        av1_nvenc: encoder_list_contains(stdout, "av1_nvenc"),
        h264_vaapi: encoder_list_contains(stdout, "h264_vaapi"),
        hevc_vaapi: encoder_list_contains(stdout, "hevc_vaapi"),
        av1_vaapi: encoder_list_contains(stdout, "av1_vaapi"),
        hevc_amf: encoder_list_contains(stdout, "hevc_amf"),
        libfdk_aac: encoder_list_contains(stdout, "libfdk_aac"),
        libmp3lame: encoder_list_contains(stdout, "libmp3lame"),
        libjxl: encoder_list_contains(stdout, "libjxl"),
    }
}

#[must_use]
pub fn parse_available_filters(ffmpeg_filters_stdout: impl AsRef<str>) -> AvailableFilters {
    let stdout = ffmpeg_filters_stdout.as_ref();

    AvailableFilters {
        lutyuv: filter_list_contains(stdout, "lutyuv"),
        hue: filter_list_contains(stdout, "hue"),
        colortemperature: filter_list_contains(stdout, "colortemperature"),
        unsharp: filter_list_contains(stdout, "unsharp"),
        gblur: filter_list_contains(stdout, "gblur"),
        hqdn3d: filter_list_contains(stdout, "hqdn3d"),
        deband: filter_list_contains(stdout, "deband"),
        vignette: filter_list_contains(stdout, "vignette"),
        bwdif: filter_list_contains(stdout, "bwdif"),
        deshake: filter_list_contains(stdout, "deshake"),
        subtitles: filter_list_contains(stdout, "subtitles"),
        highpass: filter_list_contains(stdout, "highpass"),
        lowpass: filter_list_contains(stdout, "lowpass"),
        afftdn: filter_list_contains(stdout, "afftdn"),
        deesser: filter_list_contains(stdout, "deesser"),
        bass: filter_list_contains(stdout, "bass"),
        treble: filter_list_contains(stdout, "treble"),
        acompressor: filter_list_contains(stdout, "acompressor"),
        loudnorm: filter_list_contains(stdout, "loudnorm"),
        volume: filter_list_contains(stdout, "volume"),
        stereotools: filter_list_contains(stdout, "stereotools"),
        alimiter: filter_list_contains(stdout, "alimiter"),
        lut3d: filter_list_contains(stdout, "lut3d"),
        cas: filter_list_contains(stdout, "cas"),
        atadenoise: filter_list_contains(stdout, "atadenoise"),
        nlmeans: filter_list_contains(stdout, "nlmeans"),
        deblock: filter_list_contains(stdout, "deblock"),
        fieldmatch: filter_list_contains(stdout, "fieldmatch"),
        decimate: filter_list_contains(stdout, "decimate"),
        lenscorrection: filter_list_contains(stdout, "lenscorrection"),
        delogo: filter_list_contains(stdout, "delogo"),
        setpts: filter_list_contains(stdout, "setpts"),
        fade: filter_list_contains(stdout, "fade"),
        atempo: filter_list_contains(stdout, "atempo"),
        afade: filter_list_contains(stdout, "afade"),
        dynaudnorm: filter_list_contains(stdout, "dynaudnorm"),
        silenceremove: filter_list_contains(stdout, "silenceremove"),
        adeclick: filter_list_contains(stdout, "adeclick"),
    }
}

fn encoder_list_contains(stdout: &str, name: &str) -> bool {
    let pattern = format!(r"(?m)^\s*[A-Z.]+\s+{}\s+", regex::escape(name));
    Regex::new(&pattern).map_or_else(|_| stdout.contains(name), |re| re.is_match(stdout))
}

fn filter_list_contains(stdout: &str, name: &str) -> bool {
    let pattern = format!(r"(?m)^\s*[A-Z.|]+\s+{}\s+", regex::escape(name));
    Regex::new(&pattern).map_or_else(|_| stdout.contains(name), |re| re.is_match(stdout))
}

#[cfg(test)]
mod tests {
    #[test]
    fn stabilization_capability_requires_the_exact_runtime_filter() {
        for (listing, expected) in [
            (" .. deshake V->V Stabilize shaky video.\n", true),
            (" .. deshake_opencl V->V Other filter.\n", false),
            ("", false),
        ] {
            let parsed = serde_json::to_value(super::parse_available_filters(listing)).unwrap();
            assert_eq!(parsed["deshake"], expected);
        }
    }
    use super::*;

    #[test]
    fn legacy_eq_does_not_enable_depth_preserving_color_controls() {
        let actual = parse_available_filters(" TSC eq V->V Adjust colors\n");
        assert!(!actual.lutyuv);
    }

    #[test]
    fn ffmpeg_encoder_list_args_match_sidecar_contract() {
        assert_eq!(ffmpeg_encoder_list_args(), ["-encoders"]);
    }

    #[test]
    fn ffmpeg_filter_list_args_match_sidecar_contract() {
        assert_eq!(ffmpeg_filter_list_args(), ["-filters"]);
    }

    #[test]
    fn parse_available_encoders_detects_ffmpeg_encoder_rows() {
        let stdout = "\
Encoders:
 V..... h264_videotoolbox VideoToolbox H.264 Encoder
 V..... hevc_videotoolbox VideoToolbox H.265 Encoder
 V....D h264_nvenc NVIDIA NVENC H.264 encoder
 V....D hevc_nvenc NVIDIA NVENC hevc encoder
 V....D av1_nvenc NVIDIA NVENC av1 encoder
 V..... h264_vaapi H.264 (VA-API)
 V..... hevc_vaapi HEVC (VA-API)
 V..... av1_vaapi AV1 (VA-API)
 V..... hevc_amf HEVC (AMD AMF)
 A..... libfdk_aac Fraunhofer FDK AAC
 V....D libjxl JPEG XL encoder
 A..... libmp3lame libmp3lame MP3
 V.S... mpeg2video MPEG-2 video
 A....D mp2 MP2 (MPEG audio layer 2)
 S..... dvbsub DVB subtitles
 A..... pcm_bluray PCM signed 16|20|24-bit big-endian for Blu-ray media
";

        let actual = parse_available_encoders(stdout);

        assert_eq!(
            actual,
            AvailableEncoders {
                mpeg2video: true,
                mp2: true,
                dvbsub: true,
                pcm_bluray: true,
                h264_videotoolbox: true,
                h264_nvenc: true,
                hevc_videotoolbox: true,
                hevc_nvenc: true,
                av1_nvenc: true,
                h264_vaapi: true,
                hevc_vaapi: true,
                av1_vaapi: true,
                hevc_amf: true,
                libfdk_aac: true,
                libmp3lame: true,
                libjxl: true,
            }
        );
    }

    #[test]
    fn parse_available_encoders_rejects_substring_matches() {
        let stdout = "\
Encoders:
 V..... not_h264_nvenc should not match
 A..... libmp3lame_extra should not match
";

        let actual = parse_available_encoders(stdout);

        assert_eq!(actual, AvailableEncoders::default());
    }

    #[test]
    fn parse_available_filters_detects_ffmpeg_filter_rows() {
        let stdout = "\
Filters:
 TSC lutyuv                V->V       Adjust brightness, contrast, gamma, and saturation.
 T.C hue               V->V       Adjust the hue and saturation.
 ... colortemperature  V->V       Adjust color temperature.
 ... unsharp           V->V       Sharpen or blur the input video.
 ... gblur             V->V       Apply Gaussian Blur filter.
 ... hqdn3d            V->V       Apply a High Quality 3D Denoiser.
 ... deband            V->V       Debands video.
 ... vignette          V->V       Make or reverse a vignette effect.
 ... bwdif             V->V       Deinterlace the input image.
 ... subtitles         V->V       Render subtitles.
 T.C highpass          A->A       Apply a high-pass filter.
 T.C lowpass           A->A       Apply a low-pass filter.
 ... afftdn            A->A       Denoise audio samples.
 ... deesser           A->A       Apply de-essing to the audio.
 T.C bass              A->A       Boost or cut lower frequencies.
 T.C treble            A->A       Boost or cut upper frequencies.
 ... acompressor       A->A       Audio compressor.
 ... loudnorm          A->A       EBU R128 loudness normalization
 T.C volume            A->A       Change input volume.
 ... stereotools       A->A       Apply stereo tools.
 ... alimiter          A->A       Audio lookahead limiter.
 T.. lut3d             V->V       Adjust colors using a 3D LUT.
 T.. cas               V->V       Contrast Adaptive Sharpen.
 T.. atadenoise        V->V       Apply an Adaptive Temporal Averaging Denoiser.
 T.. nlmeans           V->V       Non-local means denoiser.
 T.. deblock           V->V       Deblock video.
 ... fieldmatch        N->V       Field matching for inverse telecine.
 ... decimate          N->V       Decimate frames (post field matching filter).
 T.. lenscorrection    V->V       Rectify the image by correcting for lens distortion.
 ... delogo            V->V       Remove logo from input video.
 ... setpts            V->V       Set PTS for the output video frame.
 ... fade              V->V       Fade in/out input video.
 T.. atempo            A->A       Adjust audio tempo.
 T.. afade             A->A       Fade in/out input audio.
 T.. dynaudnorm        A->A       Dynamic Audio Normalizer.
 T.. silenceremove     A->A       Remove silence.
 T.. adeclick          A->A       Remove impulsive noise from input audio.
";

        let actual = parse_available_filters(stdout);

        assert_eq!(
            actual,
            AvailableFilters {
                lutyuv: true,
                hue: true,
                colortemperature: true,
                unsharp: true,
                gblur: true,
                hqdn3d: true,
                deband: true,
                vignette: true,
                bwdif: true,
                deshake: false,
                subtitles: true,
                highpass: true,
                lowpass: true,
                afftdn: true,
                deesser: true,
                bass: true,
                treble: true,
                acompressor: true,
                loudnorm: true,
                volume: true,
                stereotools: true,
                alimiter: true,
                lut3d: true,
                cas: true,
                atadenoise: true,
                nlmeans: true,
                deblock: true,
                fieldmatch: true,
                decimate: true,
                lenscorrection: true,
                delogo: true,
                setpts: true,
                fade: true,
                atempo: true,
                afade: true,
                dynaudnorm: true,
                silenceremove: true,
                adeclick: true,
            }
        );
    }

    #[test]
    fn parse_available_filters_rejects_substring_matches() {
        let stdout = "\
Filters:
 ... not_lutyuv             V->V should not match
 ... deesser_extra      A->A should not match
 ... not_lut3d          V->V should not match
 ... lut3d_extra        V->V should not match
 ... cas_opencl         V->V should not match
 ... atadenoise_extra   V->V should not match
 ... nlmeans_opencl     V->V should not match
 ... deblock_extra      V->V should not match
 ... fieldmatch_extra   V->V should not match
 ... decimate_extra     V->V should not match
 ... lenscorrection_opencl V->V should not match
 ... delogo_extra       V->V should not match
 ... setpts_extra       V->V should not match
 ... fade_extra         V->V should not match
 ... atempo_extra       A->A should not match
 ... afade_extra        A->A should not match
 ... dynaudnorm_extra   A->A should not match
 ... silenceremove_extra A->A should not match
 ... adeclick_extra     A->A should not match
";

        let actual = parse_available_filters(stdout);

        assert_eq!(actual, AvailableFilters::default());
    }
}
