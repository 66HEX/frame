#include "convert.h"
#include <ctype.h>
#include <math.h>
#include <stdarg.h>
#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#else
#include <pthread.h>
#endif

/* Codec names in saved presets may use the descriptor name (mp3, vp9)
 * while the library exposes a specific implementation (libmp3lame). */
const AVCodec *frame_find_encoder(const char *name) {
    const AVCodec *codec = avcodec_find_encoder_by_name(name);
    const AVCodecDescriptor *desc = avcodec_descriptor_get_by_name(name);
    if (desc && (!codec || codec->capabilities & AV_CODEC_CAP_EXPERIMENTAL)) {
        const AVCodec *preferred = avcodec_find_encoder(desc->id);
        if (preferred)
            return preferred;
    }
    return codec;
}

static int audio_output_rate(const char *requested, int source_rate, const AVCodec *codec,
                             const int *rates, const char *muxer, int channels) {
    if (requested) {
        char *end;
        errno = 0;
        long value = strtol(requested, &end, 10);
        if (errno || end == requested || *end || value <= 0 || value > INT_MAX) {
            fprintf(stderr, "Invalid audio sample rate '%s': expected positive Hz\n", requested);
            return AVERROR(EINVAL);
        }
        int supported = !rates;
        for (const int *rate = rates; rate && *rate; ++rate)
            supported |= *rate == value;
        // Match each encoded output rate before opening its resampler. RIFF
        // and ALAC write byte/bit-rate fields using signed integer products.
        if (value > INT_MAX / 2 ||
            (codec->id == AV_CODEC_ID_FLAC && value >= (1 << 20)) ||
            (codec->id == AV_CODEC_ID_OPUS && value != 48000) ||
            (codec->id == AV_CODEC_ID_ALAC && value > INT_MAX / 24 / channels) ||
            (codec->id == AV_CODEC_ID_PCM_S16LE && !strcmp(muxer, "wav") &&
             value > INT_MAX / 2 / channels))
            supported = 0;
        if (!supported) {
            fprintf(stderr, "Encoder %s cannot export audio at %ld Hz\n", codec->name, value);
            return AVERROR(EINVAL);
        }
        return (int)value;
    }
    if (!rates || !*rates)
        return source_rate;
    int closest = *rates;
    for (const int *rate = rates + 1; *rate; ++rate)
        if (llabs((int64_t)*rate - source_rate) < llabs((int64_t)closest - source_rate))
            closest = *rate;
    return closest;
}

static int append_constraints(const ConvertPlan *p, const ConvertTrack *t, const AVCodec *codec,
                              const char *muxer, AVBPrint *tail) {
    const AVCodecParameters *src = t->src->codecpar;
    int err;
    if (t->kind == 'v') {
        const char *fixed = frame_plan_opt(p, "pix_fmt");
        if (t->route.device) {
            av_bprintf(tail, "format=pix_fmts=%s", av_get_pix_fmt_name(t->route.sample_format));
            return av_bprint_is_complete(tail) ? 0 : AVERROR(ENOMEM);
        }
        const enum AVPixelFormat *fmts = NULL;
#if LIBAVCODEC_VERSION_INT >= AV_VERSION_INT(61, 13, 100)
        if ((err = avcodec_get_supported_config(NULL, codec, AV_CODEC_CONFIG_PIX_FORMAT, 0,
                                                (const void **)&fmts, NULL)) < 0)
            return err;
#else
        fmts = codec->pix_fmts;
#endif
        if (fixed) {
            enum AVPixelFormat requested = av_get_pix_fmt(fixed);
            if (requested == AV_PIX_FMT_NONE)
                return AVERROR(EINVAL);
            enum AVPixelFormat best = requested;
            if (fmts) {
                best = AV_PIX_FMT_NONE;
                for (const enum AVPixelFormat *f = fmts; *f != AV_PIX_FMT_NONE; ++f) {
                    const AVPixFmtDescriptor *desc = av_pix_fmt_desc_get(*f);
                    if (desc && !(desc->flags & AV_PIX_FMT_FLAG_HWACCEL))
                        best = av_find_best_pix_fmt_of_2(best, *f, requested, 1, NULL);
                }
            }
            if (best == AV_PIX_FMT_NONE)
                return AVERROR(EINVAL);
            av_bprintf(tail, "format=pix_fmts=%s", av_get_pix_fmt_name(best));
        } else {
            if (!fmts)
                av_bprintf(tail, "null");
            else {
                av_bprintf(tail, "format=pix_fmts=");
                int count = 0;
                for (; *fmts != AV_PIX_FMT_NONE; ++fmts) {
                    const AVPixFmtDescriptor *desc = av_pix_fmt_desc_get(*fmts);
                    if (!desc || desc->flags & AV_PIX_FMT_FLAG_HWACCEL)
                        continue;
                    av_bprintf(tail, "%s%s", count++ ? "|" : "", desc->name);
                }
                if (!count)
                    return AVERROR(ENOSYS);
            }
        }
        if (codec->id == AV_CODEC_ID_MJPEG)
            av_bprintf(tail, ":color_ranges=pc");
    } else {
        const enum AVSampleFormat *fmts = NULL;
        const int *rates = NULL;
#if LIBAVCODEC_VERSION_INT >= AV_VERSION_INT(61, 13, 100)
        if ((err = avcodec_get_supported_config(NULL, codec, AV_CODEC_CONFIG_SAMPLE_FORMAT, 0,
                                                (const void **)&fmts, NULL)) < 0 ||
            (err = avcodec_get_supported_config(NULL, codec, AV_CODEC_CONFIG_SAMPLE_RATE, 0,
                                                (const void **)&rates, NULL)) < 0)
            return err;
#else
        fmts = codec->sample_fmts;
        rates = codec->supported_samplerates;
#endif
        const char *ar = frame_track_opt(p, t, "ar");
        const char *channels = frame_track_opt(p, t, "ac");
        int channel_count = channels ? atoi(channels) : src->ch_layout.nb_channels;
        int sample_rate = audio_output_rate(ar, src->sample_rate, codec, rates, muxer,
                                            FFMAX(channel_count, 1));
        if (sample_rate <= 0)
            return sample_rate < 0 ? sample_rate : AVERROR_INVALIDDATA;
        av_bprintf(tail, "aformat=sample_rates=%d", sample_rate);
        if (fmts) {
            av_bprintf(tail, ":sample_fmts=");
            for (int i = 0; fmts[i] != AV_SAMPLE_FMT_NONE; i++)
                av_bprintf(tail, "%s%s", i ? "|" : "", av_get_sample_fmt_name(fmts[i]));
        }
        if (channels) {
            if (strcmp(channels, "1") && strcmp(channels, "2"))
                return AVERROR(EINVAL);
            av_bprintf(tail, ":channel_layouts=%s", *channels == '1' ? "mono" : "stereo");
        } else {
            const AVChannelLayout *layouts = NULL;
#if LIBAVCODEC_VERSION_INT >= AV_VERSION_INT(61, 13, 100)
            if ((err = avcodec_get_supported_config(NULL, codec, AV_CODEC_CONFIG_CHANNEL_LAYOUT, 0,
                                                    (const void **)&layouts, NULL)) < 0)
                return err;
#else
            layouts = codec->ch_layouts;
#endif
            if (layouts && layouts->nb_channels) {
                av_bprintf(tail, ":channel_layouts=");
                for (int i = 0; layouts[i].nb_channels; ++i) {
                    char layout[256];
                    err = av_channel_layout_describe(&layouts[i], layout, sizeof(layout));
                    if (err < 0 || (size_t)err >= sizeof(layout))
                        return AVERROR(EINVAL);
                    av_bprintf(tail, "%s%s", i ? "|" : "", layout);
                }
            }
        }
    }
    return av_bprint_is_complete(tail) ? 0 : AVERROR(ENOMEM);
}

static int open_subtitle_decoder(ConvertTrack *t) {
    const AVCodec *decoder = avcodec_find_decoder(t->src->codecpar->codec_id);
    if (!decoder)
        return AVERROR_DECODER_NOT_FOUND;
    t->subdecoder = avcodec_alloc_context3(decoder);
    if (!t->subdecoder)
        return AVERROR(ENOMEM);
    int err = avcodec_parameters_to_context(t->subdecoder, t->src->codecpar);
    if (err < 0)
        return err;
    t->subdecoder->pkt_timebase = t->src->time_base;
    if ((err = avcodec_open2(t->subdecoder, decoder, NULL)) < 0)
        return err;
    AVCodecContext *enc = t->encoder;
    enc->time_base = (AVRational){1, 1000};
    enc->width = t->subdecoder->width;
    enc->height = t->subdecoder->height;
    if (t->subdecoder->subtitle_header_size) {
        enc->subtitle_header =
            av_mallocz(t->subdecoder->subtitle_header_size + AV_INPUT_BUFFER_PADDING_SIZE);
        if (!enc->subtitle_header)
            return AVERROR(ENOMEM);
        memcpy(enc->subtitle_header, t->subdecoder->subtitle_header,
               t->subdecoder->subtitle_header_size);
        enc->subtitle_header_size = t->subdecoder->subtitle_header_size;
    }
    return 0;
}

static int share_local_container(const ConvertTrack *t) {
    const char *protocol = avio_find_protocol_name(t->source->path);
    if (!protocol || strcmp(protocol, "file") || !t->input->pb || !t->input->pb->seekable)
        return 0;
    // The AVIO cursor represents one seekable file. Manifest demuxers keep
    // ownership of their nested inputs and the protocols that resolve them.
    if (t->input->iformat->flags & AVFMT_NOFILE)
        return 0;
    static const char *const manifests[] = {"hls", "dash", "concat", "sdp", NULL};
    for (const char *const *name = manifests; *name; ++name)
        if (av_match_name(*name, t->input->iformat->name))
            return 0;
    return 1;
}

/* The first decoded frame proves that the input profile works on this adapter.
 * Retry only decoder initialization/first-frame failures; graph and overlay
 * errors must still identify the offending operation. */
static int negotiate_decoder(const ConvertPlan *p, ConvertTrack *t, FrameRenderPlan *request) {
    const char *pin = t->kind == 'v' ? frame_plan_opt(p, "frame_decoder") : NULL;
    if (pin && !strcmp(pin, "cpu"))
        request->hardware_device = NULL;
    if (pin && strcmp(pin, "cpu") &&
        (!request->hardware_device || strcmp(pin, request->hardware_device)))
        return AVERROR(EINVAL);
    int decoder_failed = 0;
    request->hardware_failed = &decoder_failed;
    int err = frame_render_open(&t->render, request);
    if (err < 0 && !(err == AVERROR_EOF && request->start_us > 0) &&
        err != AVERROR(ENOMEM) && decoder_failed && !pin && !request->keep_surfaces) {
        request->hardware_device = NULL;
        err = frame_render_open(&t->render, request);
        t->route.fallback = "Hardware decoding could not initialize for this source";
    }
    // A seek past EOF still has a valid stream description. Open at the start
    // to configure the encoder and drain an empty interval.
    if (err == AVERROR_EOF && request->start_us > 0) {
        request->start_us = 0;
        request->duration_us = 0;
        return negotiate_decoder(p, t, request);
    }
    if (err < 0 || t->kind != 'v')
        return err;
    if (frame_render_used_hardware(t->render))
        t->route.decoder = request->hardware_device;
    else if (request->hardware_device)
        t->route.fallback = "Hardware decoding is unavailable for this source";
    if (pin && strcmp(t->route.decoder, pin)) {
        fprintf(stderr, "The decoder changed after hardware preflight. Check the export again.\n");
        return AVERROR(ENODEV);
    }
    return 0;
}

static int prepare_render_request(const ConvertPlan *p, ConvertTrack *t, const char *graph,
                                  const char *tail, FrameRenderPlan *request) {
    if (!t->source->shared_file && t->source->mapped_count > 1 && share_local_container(t)) {
        int err = frame_media_file_open(&t->source->shared_file, t->source->path);
        if (err < 0)
            return err;
    }
    *request = (FrameRenderPlan){
        .device_context = t->route.device,
        .path = t->source->path,
        .shared_file = t->source->shared_file,
        .threads = t->kind == 'a' && t->source->mapped_count > 1 ? 1 : 0,
        .overlay = t->kind == 'v' && graph && strstr(graph, "[1:v") && p->sources_len > 1
                       ? p->sources[1].path
                       : NULL,
        .graph = graph ? graph : (t->kind == 'a' ? "anull" : "null"),
        .tail = tail,
        .audio = t->kind == 'a',
        .stream = t->src->index,
        .start_us = t->source->seek,
        .duration_us = p->duration,
        .mapped_streams = t->source->mapped,
        .mapped_count = t->source->mapped_count,
        .strict = frame_plan_opt(p, "xerror") != NULL,
        .hardware_device = t->kind == 'v' ? frame_plan_opt(p, "hwaccel") : NULL,
    };
    return 0;
}

static int find_loudnorm_segment(const char *af, size_t *seg_start, size_t *seg_end) {
    if (!af)
        return 0;
    int in_quote = 0;
    int at_filter_start = 1;
    for (size_t i = 0; af[i]; ++i) {
        char c = af[i];
        if (in_quote) {
            if (c == '\\' && af[i + 1])
                ++i;
            else if (c == '\'')
                in_quote = 0;
            continue;
        }
        if (c == '\\' && af[i + 1]) {
            at_filter_start = 0;
            ++i;
            continue;
        }
        if (c == '\'') {
            in_quote = 1;
            at_filter_start = 0;
            continue;
        }
        if (at_filter_start) {
            if (c == ' ' || c == '\t' || c == '\n' || c == '\r')
                continue;
            if (!strncmp(af + i, "loudnorm=", 9)) {
                size_t j = i + 9;
                int arg_quote = 0;
                while (af[j]) {
                    char ac = af[j];
                    if (arg_quote) {
                        if (ac == '\\' && af[j + 1])
                            ++j;
                        else if (ac == '\'')
                            arg_quote = 0;
                    } else {
                        if (ac == '\\' && af[j + 1])
                            ++j;
                        else if (ac == '\'')
                            arg_quote = 1;
                        else if (ac == ',' || ac == ';' || ac == '[')
                            break;
                    }
                    ++j;
                }
                while (j > i + 9 && (af[j - 1] == ' ' || af[j - 1] == '\t' ||
                                     af[j - 1] == '\n' || af[j - 1] == '\r'))
                    --j;
                *seg_start = i;
                *seg_end = j;
                return 1;
            }
            at_filter_start = 0;
        }
        if (c == ',' || c == ';' || c == ']')
            at_filter_start = 1;
    }
    return 0;
}

static int option_matches_any(const char *tok, size_t len, const char *const *keys) {
    const char *eq = memchr(tok, '=', len);
    size_t key_len = eq ? (size_t)(eq - tok) : len;
    for (; *keys; ++keys)
        if (strlen(*keys) == key_len && !strncmp(tok, *keys, key_len))
            return 1;
    return 0;
}

static int rewrite_loudnorm_graph(const char *af, size_t seg_start, size_t seg_end,
                                  const char *const *strip_keys, const char *append_opts,
                                  char **out) {
    *out = NULL;
    AVBPrint bp;
    av_bprint_init(&bp, 256, AV_BPRINT_SIZE_UNLIMITED);
    if (seg_start)
        av_bprint_append_data(&bp, af, (unsigned)seg_start);
    av_bprintf(&bp, "loudnorm=");
    int first_opt = 1;
    size_t pos = seg_start + 9;
    while (pos < seg_end) {
        size_t tok_start = pos;
        int quote = 0;
        while (pos < seg_end) {
            char c = af[pos];
            if (quote) {
                if (c == '\\' && pos + 1 < seg_end)
                    ++pos;
                else if (c == '\'')
                    quote = 0;
            } else {
                if (c == '\\' && pos + 1 < seg_end)
                    ++pos;
                else if (c == '\'')
                    quote = 1;
                else if (c == ':')
                    break;
            }
            ++pos;
        }
        size_t tok_end = pos;
        if (pos < seg_end && af[pos] == ':')
            ++pos;
        if (tok_end > tok_start &&
            !option_matches_any(af + tok_start, tok_end - tok_start, strip_keys)) {
            if (!first_opt)
                av_bprint_chars(&bp, ':', 1);
            av_bprint_append_data(&bp, af + tok_start, (unsigned)(tok_end - tok_start));
            first_opt = 0;
        }
    }
    av_bprintf(&bp, "%s%s%s", first_opt ? "" : ":", append_opts, af + seg_end);
    if (!av_bprint_is_complete(&bp)) {
        av_bprint_finalize(&bp, NULL);
        return AVERROR(ENOMEM);
    }
    return av_bprint_finalize(&bp, out);
}

#ifdef _WIN32
static SRWLOCK loudnorm_log_lock = SRWLOCK_INIT;
#define LOUDNORM_LOG_LOCK() AcquireSRWLockExclusive(&loudnorm_log_lock)
#define LOUDNORM_LOG_UNLOCK() ReleaseSRWLockExclusive(&loudnorm_log_lock)
#else
static pthread_mutex_t loudnorm_log_lock = PTHREAD_MUTEX_INITIALIZER;
#define LOUDNORM_LOG_LOCK() pthread_mutex_lock(&loudnorm_log_lock)
#define LOUDNORM_LOG_UNLOCK() pthread_mutex_unlock(&loudnorm_log_lock)
#endif

static struct {
    int active;
    int saved_level;
    AVBPrint json;
} loudnorm_log_state;

static void loudnorm_log_callback(void *avcl, int level, const char *fmt, va_list vl) {
    int plain = level >= 0 ? (level & 0xff) : level;
    LOUDNORM_LOG_LOCK();
    if (!loudnorm_log_state.active) {
        LOUDNORM_LOG_UNLOCK();
        av_log_default_callback(avcl, level, fmt, vl);
        return;
    }
    int saved_level = loudnorm_log_state.saved_level;
    if (plain == AV_LOG_INFO) {
        char line[4096];
        int print_prefix = 1;
        va_list copy;
        va_copy(copy, vl);
        av_log_format_line(avcl, level, fmt, copy, line, sizeof(line), &print_prefix);
        va_end(copy);
        if (line[0] == '[') {
            const char *close = strchr(line, ']');
            if (close) {
                for (const char *p = line + 1; p + 8 <= close; ++p) {
                    if (!strncmp(p, "loudnorm", 8)) {
                        const char *body = close[1] == ' ' ? close + 2 : close + 1;
                        av_bprintf(&loudnorm_log_state.json, "%s", body);
                        LOUDNORM_LOG_UNLOCK();
                        return;
                    }
                }
            }
        }
    }
    LOUDNORM_LOG_UNLOCK();
    if (plain <= saved_level)
        av_log_default_callback(avcl, level, fmt, vl);
}

typedef struct {
    double input_i;
    double input_tp;
    double input_lra;
    double input_thresh;
    double target_offset;
} LoudnormStats;

static int parse_json_number(const char *json, const char *key, double min_val, double max_val,
                             double *out) {
    size_t key_len = strlen(key);
    const char *p = json;
    while ((p = strstr(p, key)) != NULL) {
        if (p == json || p[-1] != '"' || p[key_len] != '"') {
            p += key_len;
            continue;
        }
        const char *q = p + key_len + 1;
        while (*q == ' ' || *q == '\t' || *q == '\r' || *q == '\n')
            ++q;
        if (*q != ':') {
            p = q;
            continue;
        }
        ++q;
        while (*q == ' ' || *q == '\t' || *q == '\r' || *q == '\n')
            ++q;
        int quoted = (*q == '"');
        if (quoted) {
            ++q;
            while (*q == ' ' || *q == '\t')
                ++q;
        }
        char *end = NULL;
        errno = 0;
        double val = strtod(q, &end);
        if (end == q)
            return 0;
        if (quoted) {
            while (*end == ' ' || *end == '\t')
                ++end;
            if (*end != '"')
                return 0;
        } else if (*end && *end != ',' && *end != '}' && !isspace((unsigned char)*end)) {
            return 0;
        }
        if (isnan(val) || val < min_val || val > max_val)
            return 0;
        *out = val;
        return 1;
    }
    return 0;
}

static int parse_loudnorm_stats(const char *json, LoudnormStats *stats) {
    return parse_json_number(json, "input_i", -99.0, 0.0, &stats->input_i) &&
           parse_json_number(json, "input_tp", -99.0, 99.0, &stats->input_tp) &&
           parse_json_number(json, "input_lra", 0.0, 99.0, &stats->input_lra) &&
           parse_json_number(json, "input_thresh", -99.0, 0.0, &stats->input_thresh) &&
           parse_json_number(json, "target_offset", -99.0, 99.0, &stats->target_offset);
}

int frame_analyze_loudnorm(const ConvertPlan *p, ConvertTrack *t, const AVFormatContext *out) {
    if (t->kind != 'a')
        return 0;
    const char *codec_name = frame_track_opt(p, t, "c");
    if (!codec_name)
        return AVERROR_ENCODER_NOT_FOUND;
    if (!strcmp(codec_name, "copy"))
        return 0;
    const char *af = frame_track_opt(p, t, "af");
    size_t seg_start = 0, seg_end = 0;
    if (!find_loudnorm_segment(af, &seg_start, &seg_end))
        return 0;
    const AVCodec *codec = frame_find_encoder(codec_name);
    if (!codec || codec->type != AVMEDIA_TYPE_AUDIO)
        return AVERROR_ENCODER_NOT_FOUND;

    static const char *const pass1_strip[] = {"print_format", "stats_file", NULL};
    static const char *const pass2_strip[] = {
        "measured_I", "measured_i", "measured_LRA", "measured_lra", "measured_TP",
        "measured_tp", "measured_thresh", "offset", "linear", NULL};

    AVBPrint tail;
    av_bprint_init(&tail, 128, AV_BPRINT_SIZE_UNLIMITED);
    char *pass1_graph = NULL;
    char *captured = NULL;
    FrameRenderer *render = NULL;
    int err = append_constraints(p, t, codec, out->oformat->name, &tail);
    if (err >= 0)
        err = rewrite_loudnorm_graph(af, seg_start, seg_end, pass1_strip, "print_format=json",
                                     &pass1_graph);
    FrameRenderPlan request = {0};
    if (err >= 0)
        err = prepare_render_request(p, t, pass1_graph, tail.str, &request);
    if (err >= 0) {
        int saved_level = av_log_get_level();
        LOUDNORM_LOG_LOCK();
        av_bprint_init(&loudnorm_log_state.json, 0, AV_BPRINT_SIZE_UNLIMITED);
        loudnorm_log_state.saved_level = saved_level;
        loudnorm_log_state.active = 1;
        LOUDNORM_LOG_UNLOCK();
        if (saved_level < AV_LOG_INFO)
            av_log_set_level(AV_LOG_INFO);
        av_log_set_callback(loudnorm_log_callback);

        err = frame_render_open(&render, &request);
        if (err == AVERROR_EOF) {
            // Empty interval (e.g., seek past EOF): fall back to 1-pass cleanly.
            err = 0;
        } else if (err >= 0) {
            AVFrame *frame = av_frame_alloc();
            if (!frame) {
                err = AVERROR(ENOMEM);
            } else {
                AVRational tb;
                while ((err = frame_render_next(render, frame, &tb)) >= 0)
                    av_frame_unref(frame);
                if (err == AVERROR_EOF)
                    err = 0;
                av_frame_free(&frame);
            }
        }
        // loudnorm prints its JSON summary inside uninit() during graph teardown.
        frame_render_close(&render);
        av_log_set_callback(av_log_default_callback);
        av_log_set_level(saved_level);

        LOUDNORM_LOG_LOCK();
        loudnorm_log_state.active = 0;
        int complete = av_bprint_is_complete(&loudnorm_log_state.json);
        int json_err = av_bprint_finalize(&loudnorm_log_state.json,
                                          complete && err >= 0 ? &captured : NULL);
        LOUDNORM_LOG_UNLOCK();
        if (err >= 0 && (!complete || json_err < 0))
            err = AVERROR(ENOMEM);
    }
    if (err >= 0 && captured) {
        LoudnormStats stats;
        // Below-gate audio can have undefined integrated loudness. Only a
        // true peak of -inf confirms silence, for which gain is undefined.
        double peak;
        if (parse_json_number(captured, "input_tp", -INFINITY, -INFINITY, &peak)) {
            t->loudnorm_af = av_asprintf("%.*sanull%s", (int)seg_start, af, af + seg_end);
            if (!t->loudnorm_af)
                err = AVERROR(ENOMEM);
        } else if (parse_loudnorm_stats(captured, &stats)) {
            char measured[256];
            int n = snprintf(measured, sizeof(measured),
                             "measured_I=%.2f:measured_LRA=%.2f:measured_TP=%.2f:"
                             "measured_thresh=%.2f:offset=%.2f:linear=true",
                             stats.input_i, stats.input_lra, stats.input_tp, stats.input_thresh,
                             stats.target_offset);
            if (n < 0 || (size_t)n >= sizeof(measured))
                err = AVERROR(ENOMEM);
            else
                err = rewrite_loudnorm_graph(af, seg_start, seg_end, pass2_strip, measured,
                                             &t->loudnorm_af);
        }
    }
    av_free(captured);
    av_free(pass1_graph);
    av_bprint_finalize(&tail, NULL);
    return err;
}

static int open_render(const ConvertPlan *p, ConvertTrack *t, const AVCodec *codec, const char *muxer) {
    AVBPrint tail;
    av_bprint_init(&tail, 128, AV_BPRINT_SIZE_UNLIMITED);
    int err = append_constraints(p, t, codec, muxer, &tail);
    if (err >= 0) {
        const char *graph =
            t->kind == 'a' ? (t->loudnorm_af ? t->loudnorm_af : frame_track_opt(p, t, "af"))
                           : frame_plan_opt(p, "filter_complex");
        if (!graph && t->kind == 'v')
            graph = frame_plan_opt(p, "vf");
        FrameRenderPlan request = {0};
        err = prepare_render_request(p, t, graph, tail.str, &request);
        if (err >= 0) {
            const char *filter_pin = t->kind == 'v' ? frame_plan_opt(p, "frame_filters") : NULL;
            const char *decoder_pin = frame_plan_opt(p, "frame_decoder");
            int try_surfaces = (p->preflight || filter_pin) && !p->host_filters &&
                               (!filter_pin || strcmp(filter_pin, "cpu")) &&
                               (!decoder_pin || strcmp(decoder_pin, "cpu")) && !request.overlay;
            const char *surface_graph = try_surfaces
                ? frame_surface_graph(codec, request.hardware_device, graph) : NULL;
            if (filter_pin && strcmp(filter_pin, "cpu") &&
                (!surface_graph || strcmp(filter_pin, request.hardware_device)))
                err = AVERROR(ENOSYS);
            if (surface_graph) {
                t->route.filters = request.hardware_device;
                request.graph = surface_graph;
                request.keep_surfaces = 1;
                request.tail = "null";
            }
            if (err >= 0)
                err = negotiate_decoder(p, t, &request);
            if (err >= 0 && !surface_graph && request.hardware_device &&
                !t->route.fallback && ((graph && strcmp(graph, "null")) || p->host_filters))
                t->route.fallback = "The selected filters or pixel format require CPU processing";
        }
    }
    av_bprint_finalize(&tail, NULL);
    if (err < 0)
        return err;
    AVFilterContext *sink = frame_render_sink(t->render);
    AVCodecContext *ctx = t->encoder;
    if (t->kind == 'a') {
        ctx->sample_rate = av_buffersink_get_sample_rate(sink);
        ctx->sample_fmt = av_buffersink_get_format(sink);
        ctx->time_base = (AVRational){1, ctx->sample_rate};
        if ((err = av_buffersink_get_ch_layout(sink, &ctx->ch_layout)) < 0)
            return err;
    } else {
        ctx->width = av_buffersink_get_w(sink);
        ctx->height = av_buffersink_get_h(sink);
        ctx->pix_fmt = av_buffersink_get_format(sink);
        AVBufferRef *surface = av_buffersink_get_hw_frames_ctx(sink);
        if (surface) {
            const AVHWFramesContext *pool = (AVHWFramesContext *)surface->data;
            const char *fixed = frame_plan_opt(p, "pix_fmt");
            const AVPixFmtDescriptor *actual = av_pix_fmt_desc_get(pool->sw_format);
            const AVPixFmtDescriptor *requested = fixed ? av_pix_fmt_desc_get(av_get_pix_fmt(fixed)) : NULL;
            // A surface route can preserve the selected chroma layout/depth.
            // Format changes must go through the ordinary constrained graph.
            if (!actual || (fixed && (!requested ||
                (requested->flags & AV_PIX_FMT_FLAG_RGB) != (actual->flags & AV_PIX_FMT_FLAG_RGB) ||
                requested->nb_components != actual->nb_components ||
                requested->log2_chroma_w != actual->log2_chroma_w ||
                requested->log2_chroma_h != actual->log2_chroma_h ||
                requested->comp[0].depth != actual->comp[0].depth)))
                return AVERROR(ENOSYS);
            if (t->route.device && pool->sw_format != t->route.sample_format)
                return AVERROR(ENOSYS);
            ctx->hw_frames_ctx = av_buffer_ref(surface);
            if (!ctx->hw_frames_ctx)
                return AVERROR(ENOMEM);
            t->route.upload = 0;
            t->route.sample_format = pool->sw_format;
        } else {
            t->route.sample_format = ctx->pix_fmt;
        }
        const char *pin = frame_plan_opt(p, "frame_format");
        if (pin && strcmp(pin, av_get_pix_fmt_name(t->route.sample_format))) {
            fprintf(stderr, "The pixel format changed after hardware preflight. Check the export again.\n");
            return AVERROR(EINVAL);
        }
        if (!surface && (err = frame_prepare_surface(ctx, &t->route)) < 0)
            return err;
        ctx->sample_aspect_ratio = av_buffersink_get_sample_aspect_ratio(sink);
        ctx->framerate = av_buffersink_get_frame_rate(sink);
        if (!ctx->framerate.num)
            ctx->framerate = av_guess_frame_rate(t->input, t->src, NULL);
        if (ctx->framerate.num <= 0 || ctx->framerate.den <= 0)
            ctx->framerate = (AVRational){25, 1};
        const char *rate = frame_plan_opt(p, "r");
        if (rate && (err = av_parse_video_rate(&ctx->framerate, rate)) < 0)
            return err;
        ctx->time_base = av_inv_q(ctx->framerate);
        ctx->flags |= AV_CODEC_FLAG_FRAME_DURATION;
        ctx->colorspace = t->src->codecpar->color_space;
        ctx->color_range = t->src->codecpar->color_range;
#if LIBAVFILTER_VERSION_MAJOR >= 10
        ctx->colorspace = av_buffersink_get_colorspace(sink);
        ctx->color_range = av_buffersink_get_color_range(sink);
#endif
        ctx->color_primaries = t->src->codecpar->color_primaries;
        ctx->color_trc = t->src->codecpar->color_trc;
        t->dst->avg_frame_rate = ctx->framerate;
    }
    return 0;
}

static int set_pass_options(const ConvertPlan *p, AVCodecContext *ctx, AVDictionary **options) {
    ctx->flags |= p->video_pass == 1 ? AV_CODEC_FLAG_PASS1 : AV_CODEC_FLAG_PASS2;
    const char *codec = ctx->codec->name;
    if (!strcmp(codec, "libvpx-vp9")) {
        // libvpx exports its entire base64 statistics block when drained.
        // The caller owns stats_in until the second encoder is closed.
        ctx->stats_in = p->vpx_stats;
        return 0;
    }
    if (!strcmp(codec, "libx264"))
        return av_dict_set(options, "stats", p->stats_path, 0);

    // Set the x265 dictionary directly. Windows drive letters and colons in
    // filenames must remain part of the filename. Older libavcodec releases
    // also require pass and stats through this dictionary.
    AVDictionary *params = NULL;
    const AVDictionaryEntry *existing = av_dict_get(*options, "x265-params", NULL, 0);
    int err = existing ? av_dict_parse_string(&params, existing->value, "=", ":", 0) : 0;
    if (err >= 0)
        err = av_dict_set(&params, "pass", p->video_pass == 1 ? "1" : "2", 0);
    if (err >= 0)
        err = av_dict_set(&params, "stats", p->stats_path, 0);
    if (err >= 0)
        err = av_opt_set_dict_val(ctx->priv_data, "x265-params", params, 0);
    av_dict_free(&params);
    if (err >= 0)
        err = av_dict_set(options, "x265-params", NULL, 0);
    return err;
}

static int open_codec(const ConvertPlan *p, ConvertTrack *t, const AVCodec *codec) {
    static const char *const video[] = {"b",
                                        "g",
                                        "bf",
                                        "crf",
                                        "rc",
                                        "cq",
                                        "deadline",
                                        "cpu-used",
                                        "preset",
                                        "spatial-aq",
                                        "temporal-aq",
                                        "allow_sw",
                                        "huffman",
                                        "distance",
                                        "lossless",
                                        "quality",
                                        "compression_level",
                                        "compression_algo",
                                        "pred",
                                        "x265-params",
                                        NULL};
    static const char *const audio[] = {"b", "vbr", NULL};
    const char *const *names = t->kind == 'a' ? audio : video;
    AVDictionary *options = NULL;
    int err = 0;
    for (; t->kind != 's' && *names; names++) {
        const char *value = frame_track_opt(p, t, *names);
        if (value && (err = av_dict_set(&options, *names, value, 0)) < 0)
            goto end;
    }
    const char *quality = frame_track_opt(p, t, "q");
    if (quality) {
        t->encoder->flags |= AV_CODEC_FLAG_QSCALE;
        t->encoder->global_quality = FF_QP2LAMBDA * atoi(quality);
    }
    if (p->video_pass && t->kind == 'v' && (err = set_pass_options(p, t->encoder, &options)) < 0)
        goto end;
    err = avcodec_open2(t->encoder, codec, &options);
    if (err >= 0 && av_dict_count(options)) {
        fprintf(stderr, "Encoder %s does not accept option %s\n", codec->name,
                av_dict_get(options, "", NULL, AV_DICT_IGNORE_SUFFIX)->key);
        err = AVERROR_OPTION_NOT_FOUND;
    }
end:
    av_dict_free(&options);
    return err;
}

int frame_prepare_encoder(const ConvertPlan *p, ConvertTrack *t, AVFormatContext *out,
                          const char *name) {
    const AVCodec *codec = frame_find_encoder(name);
    if (!codec || codec->type != t->src->codecpar->codec_type)
        return AVERROR_ENCODER_NOT_FOUND;
    t->encoder = avcodec_alloc_context3(codec);
    t->frame = av_frame_alloc();
    if (!t->encoder || !t->frame)
        return AVERROR(ENOMEM);
    // Radeon VA-API can rewrite the VPS/SPS/PPS in the encoded access unit.
    // Let movenc build hvcC from that first packet instead of libavcodec's
    // pre-encode extradata, which can describe different slice parameters.
    int in_band_hevc = !strcmp(name, "hevc_vaapi") && av_match_name(out->oformat->name, "mp4,mov");
    if ((out->oformat->flags & AVFMT_GLOBALHEADER) && !in_band_hevc)
        t->encoder->flags |= AV_CODEC_FLAG_GLOBAL_HEADER;
    if (t->kind == 'v') {
        enum AVPixelFormat samples = frame_surface_samples(codec, frame_plan_opt(p, "pix_fmt"),
                                                           t->src->codecpar->format);
        int rc = frame_hardware_route(&t->route, codec, samples, frame_plan_opt(p, "frame_device"),
                                      p->first_adapter);
        if (rc < 0) {
            fprintf(stderr, "Cannot open %s on a compatible adapter: %s\n", name, av_err2str(rc));
            return rc;
        }
    }
    int err = t->kind == 's' ? open_subtitle_decoder(t) : open_render(p, t, codec, out->oformat->name);
    if (err < 0 || (err = open_codec(p, t, codec)) < 0)
        return err;
    if (t->kind == 'a' && t->encoder->frame_size) {
        t->audio_input = av_frame_alloc();
        if (!t->audio_input)
            return AVERROR(ENOMEM);
    }
    if (t->kind == 'v') {
        FrameCadence *c = &t->cadence;
        c->previous = av_frame_alloc();
        c->current = av_frame_alloc();
        if (!c->previous || !c->current)
            return AVERROR(ENOMEM);
        c->fixed = frame_plan_opt(p, "r") != NULL || (!(out->oformat->flags & AVFMT_VARIABLE_FPS) &&
                                                      strcmp(out->oformat->name, "avi"));
        if (frame_plan_opt(p, "fps_mode") || out->oformat->flags & AVFMT_NOTIMESTAMPS)
            c->fixed = 0;
        c->preserve_initial_offset =
            t->input->nb_streams == 1 && !frame_plan_opt(p, "filter_complex");
    }
    t->packet_tb = t->encoder->time_base;
    t->dst->time_base = t->packet_tb;
    return avcodec_parameters_from_context(t->dst->codecpar, t->encoder);
}

int frame_encode_subtitle(ConvertTrack *t, AVPacket *output) {
    int err;
    AVSubtitle sub = {0};
    int got = 0;
    err = avcodec_decode_subtitle2(t->subdecoder, &sub, &got, t->raw);
    if (err >= 0 && got) {
        /* DVB full-frame bitmaps can exceed a megabyte. The advertised
         * encoder interface takes a caller-owned buffer, not an AVPacket. */
        const int capacity = 4 * 1024 * 1024;
        err = av_new_packet(output, capacity);
        if (err >= 0) {
            int64_t pts = t->raw->pts;
            int64_t duration = t->raw->duration;
            if (sub.end_display_time > sub.start_display_time && sub.end_display_time < UINT32_MAX)
                duration = av_rescale_q(sub.end_display_time - sub.start_display_time,
                                        (AVRational){1, 1000}, t->src->time_base);
            if (pts != AV_NOPTS_VALUE)
                pts +=
                    av_rescale_q(sub.start_display_time, (AVRational){1, 1000}, t->src->time_base);
            sub.start_display_time = 0;
            err = avcodec_encode_subtitle(t->encoder, output->data, capacity, &sub);
            if (err >= 0) {
                av_shrink_packet(output, err);
                output->pts = output->dts = pts;
                output->duration = duration;
                output->flags |= AV_PKT_FLAG_KEY;
                av_packet_rescale_ts(output, t->src->time_base, t->packet_tb);
            }
        }
    }
    avsubtitle_free(&sub);
    av_packet_unref(t->raw);
    return err < 0 ? err : got ? 0 : AVERROR(EAGAIN);
}

/* Keep the unconsumed input outside libavfilter. A format change rebuilds the
 * graph, but the encoder still needs every sample in its partially filled
 * block. */
static int read_audio_block(ConvertTrack *t) {
    AVCodecContext *ctx = t->encoder;
    AVFrame *block = t->frame, *in = t->audio_input;
    int filled = 0;
    if (t->audio_eof)
        return AVERROR_EOF;
    while (filled < ctx->frame_size) {
        if (t->consumed_samples == in->nb_samples) {
            if (t->audio_eof)
                break;
            av_frame_unref(in);
            int rc = frame_render_next(t->render, in, &t->audio_input_tb);
            if (rc == AVERROR_EOF) {
                t->audio_eof = 1;
                break;
            }
            if (rc < 0)
                return rc;
            if (in->format != ctx->sample_fmt || in->sample_rate != ctx->sample_rate ||
                av_channel_layout_compare(&in->ch_layout, &ctx->ch_layout))
                return AVERROR_INPUT_CHANGED;
            t->consumed_samples = 0;
        }
        if (!filled) {
            int rc = av_frame_copy_props(block, in);
            if (rc < 0 || (rc = av_channel_layout_copy(&block->ch_layout, &ctx->ch_layout)) < 0)
                return rc;
            block->format = ctx->sample_fmt;
            block->sample_rate = ctx->sample_rate;
            block->nb_samples = ctx->frame_size;
            block->time_base = ctx->time_base;
            block->pts =
                in->pts == AV_NOPTS_VALUE
                    ? AV_NOPTS_VALUE
                    : av_sat_add64(av_rescale_q(in->pts, t->audio_input_tb, ctx->time_base),
                                   t->consumed_samples);
            if ((rc = av_frame_get_buffer(block, 0)) < 0)
                return rc;
        }
        int take = FFMIN(ctx->frame_size - filled, in->nb_samples - t->consumed_samples);
        int rc =
            av_samples_copy(block->extended_data, in->extended_data, filled, t->consumed_samples,
                            take, ctx->ch_layout.nb_channels, ctx->sample_fmt);
        if (rc < 0)
            return rc;
        filled += take;
        t->consumed_samples += take;
    }
    if (!filled)
        return AVERROR_EOF;
    block->nb_samples = filled;
    block->duration = filled;
    return 0;
}

int frame_read_encoded(ConvertTrack *t, AVPacket *packet) {
    for (;;) {
        int err = avcodec_receive_packet(t->encoder, packet);
        if (err != AVERROR(EAGAIN))
            return err;
        if (t->source_done)
            return AVERROR_BUG;
        AVRational tb;
        if (t->frame_limit >= 0 && t->frames >= t->frame_limit)
            err = AVERROR_EOF;
        else if (t->kind == 'v') {
            err = frame_cadence_next(t);
            tb = t->encoder->time_base;
        } else if (t->audio_input) {
            err = read_audio_block(t);
            tb = t->encoder->time_base;
        } else
            err = frame_render_next(t->render, t->frame, &tb);
        if (err == AVERROR_EOF) {
            t->source_done = 1;
            err = avcodec_send_frame(t->encoder, NULL);
        } else if (err >= 0) {
            t->frame->pts = av_rescale_q_rnd(t->frame->pts, tb, t->encoder->time_base,
                                             AV_ROUND_NEAR_INF | AV_ROUND_PASS_MINMAX);
            t->frame->duration = av_rescale_q(t->frame->duration, tb, t->encoder->time_base);
            t->frame->pict_type = AV_PICTURE_TYPE_NONE;
            if (t->encoder->flags & AV_CODEC_FLAG_QSCALE)
                t->frame->quality = t->encoder->global_quality;
            err = t->kind == 'v' ? frame_send_video_frame(t->encoder, t->frame)
                                 : avcodec_send_frame(t->encoder, t->frame);
            if (t->analysis_io && err >= 0 && t->frame->pts != AV_NOPTS_VALUE) {
                int64_t end = av_rescale_q(av_sat_add64(t->frame->pts, t->frame->duration),
                                           t->encoder->time_base, AV_TIME_BASE_Q);
                t->analysis_end = FFMAX(t->analysis_end, end);
                frame_output_stats(t->analysis_io, t->frames + 1, t->analysis_end);
            }
            av_frame_unref(t->frame);
            t->frames++;
        }
        if (err < 0)
            return err;
    }
}
