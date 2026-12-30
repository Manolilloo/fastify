// El oído de Fastify: escucha una canción y dice, para cada trozo de una letra que ya se sabe, a qué instante del
// sonido atiende Whisper al leerlo. No transcribe: por cada tramo, una pasada del codificador y otra del decodificador.
// Va en un programa aparte para que toda su memoria se devuelva al acabar y un fallo suyo no toque la música.
//
//   fastify-oido <modelo> <wav mono de 16 kHz> <idioma> <hilos>
//
// Por la entrada, los tramos: «W inicio_ms fin_ms» y debajo sus líneas, «L número texto».
// Por la salida, cada tramo en cuanto está (enteros de 32 bits y decimales de 32 bits, tal cual):
//   inicio_ms, trozos, instantes | por trozo: línea, byte inicial, byte final, encaje | trozos × instantes
// Un instante son 20 ms.
#include "whisper.cpp"

#include <fcntl.h>
#include <io.h>
#include <iostream>
#include <windows.h>

// Lo más largo que se escucha de una vez y lo más que se lee: la memoria se reserva para esto, no para los 30 s de Whisper.
static constexpr int AUDIO = 704, TEXT = 224, RATE = 16000, FRAME = RATE / 50;

static void quiet(ggml_log_level, const char *, void *) {}

static void put(const void * p, size_t n) {
    if (fwrite(p, 1, n, stdout) != n) exit(9); // Fastify se ha cerrado
}

static std::vector<float> read_wav(const char * path) {
    std::vector<float> out;
    wchar_t wide[1024];
    if (!MultiByteToWideChar(CP_UTF8, 0, path, -1, wide, 1024)) return out;
    FILE * f = _wfopen(wide, L"rb");
    if (!f) return out;
    fseek(f, 44, SEEK_SET);
    int16_t some[4096];
    for (size_t n; (n = fread(some, 2, 4096, f)) > 0;) {
        for (size_t i = 0; i < n; ++i) out.push_back(some[i] / 32768.0f);
    }
    fclose(f);
    return out;
}

struct Window { int from, to; std::vector<std::pair<int, std::string>> lines; };
struct Piece { int32_t line, from, to; float fit; };

int wmain(int argc, wchar_t ** wargv) {
    if (argc < 5) return 2;
    std::vector<std::string> args(argc);
    for (int i = 0; i < argc; ++i) {
        char s[4096];
        if (!WideCharToMultiByte(CP_UTF8, 0, wargv[i], -1, s, sizeof s, nullptr, nullptr)) return 2;
        args[i] = s;
    }
    // Después de todo lo demás, y en los núcleos y a la velocidad que menos gastan.
    SetPriorityClass(GetCurrentProcess(), BELOW_NORMAL_PRIORITY_CLASS);
    PROCESS_POWER_THROTTLING_STATE eco = { PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_EXECUTION_SPEED };
    if (!getenv("OIDO_RAPIDO")) SetProcessInformation(GetCurrentProcess(), ProcessPowerThrottling, &eco, sizeof eco);
    _setmode(_fileno(stdout), _O_BINARY);
    whisper_log_set(quiet, nullptr);
    const int threads = std::max(1, atoi(args[4].c_str()));

    std::vector<Window> windows;
    for (std::string row; std::getline(std::cin, row);) {
        if (row.size() < 3) continue;
        if (row[0] == 'W') {
            Window w;
            if (sscanf(row.c_str() + 1, "%d %d", &w.from, &w.to) == 2) windows.push_back(std::move(w));
        } else if (row[0] == 'L' && !windows.empty()) {
            const size_t s = row.find(' ', 2);
            if (s != std::string::npos) windows.back().lines.push_back({ atoi(row.c_str() + 2), row.substr(s + 1) });
        }
    }
    const auto pcm = read_wav(args[2].c_str());
    if (pcm.empty()) return 3;

    auto cp = whisper_context_default_params();
    cp.use_gpu = false;
    cp.flash_attn = false;
    cp.dtw_token_timestamps = true;
    cp.dtw_aheads_preset = WHISPER_AHEADS_TINY;
    auto * ctx = whisper_init_from_file_with_params_no_state(args[1].c_str(), cp);
    if (!ctx) return 4;
    ctx->model.hparams.n_audio_ctx = AUDIO;
    ctx->model.hparams.n_text_ctx = TEXT;
    auto * st = whisper_init_state(ctx);
    if (!st) return 4;
    const int lang = whisper_lang_id(args[3].c_str());
    const std::vector<whisper_token> head = { whisper_token_sot(ctx), whisper_token_lang(ctx, lang < 0 ? 0 : lang), whisper_token_transcribe(ctx), whisper_token_not(ctx) };
    const int vocab = whisper_n_vocab(ctx);

    for (const auto & w : windows) {
        const size_t from = std::min(pcm.size(), size_t(std::max(0, w.from)) * (RATE / 1000));
        const size_t to = std::min({ pcm.size(), size_t(std::max(0, w.to)) * (RATE / 1000), from + size_t(AUDIO - 64) * FRAME });
        const int frames = to > from ? int((to - from) / FRAME) : 0;
        if (frames < 10) continue;

        std::vector<whisper_token> tokens = head;
        std::vector<Piece> pieces;
        for (const auto & l : w.lines) {
            int at = -1; // el espacio de delante no es de la letra
            for (const auto t : tokenize(ctx->vocab, " " + l.second)) {
                if (tokens.size() + 1 >= size_t(TEXT)) break;
                const int n = int(ctx->vocab.id_to_token.at(t).size());
                tokens.push_back(t);
                pieces.push_back({ l.first, std::max(0, at), at + n, 0.0f });
                at += n;
            }
        }
        if (pieces.empty()) continue;
        tokens.push_back(whisper_token_eot(ctx));

        st->exp_n_audio_ctx = std::min(AUDIO, (frames + 127) / 64 * 64);
        if (whisper_pcm_to_mel_with_state(ctx, st, pcm.data() + from, int(to - from), threads) != 0) return 5;
        if (!whisper_encode_internal(*ctx, *st, 0, threads, nullptr, nullptr)) return 6;
        whisper_kv_cache_clear(st->kv_self);
        whisper_batch_prep_legacy(st->batch, tokens.data(), int(tokens.size()), 0, 0);
        for (size_t i = 0; i < tokens.size(); ++i) st->batch.logits[i] = 1;
        if (!whisper_decode_internal(*ctx, *st, st->batch, threads, true, nullptr, nullptr)) return 7;

        // Lo que esperaba oír en cada momento: si la letra no es la de esta canción, encaja mal.
        for (size_t i = 0; i < pieces.size(); ++i) {
            const float * v = st->logits.data() + size_t(vocab) * (head.size() - 1 + i);
            const float top = *std::max_element(v, v + vocab);
            double sum = 0;
            for (int k = 0; k < vocab; ++k) sum += exp(double(v[k] - top));
            pieces[i].fit = float(v[tokens[head.size() + i]] - top - log(sum));
        }
        // Media de las cabezas que siguen el sonido, cada una comparada con los demás trozos en el mismo instante.
        const auto * q = st->aheads_cross_QKs;
        const size_t nt = size_t(q->ne[0]), na = size_t(q->ne[1]), nh = size_t(q->ne[2]);
        std::vector<float> all(nt * na * nh), out(pieces.size() * frames, 0.0f);
        ggml_backend_tensor_get(q, all.data(), 0, all.size() * sizeof(float));
        for (size_t h = 0; h < nh; ++h) {
            for (int t = 0; t < frames; ++t) {
                const float * r = all.data() + (h * na + t) * nt;
                float mean = 0, var = 0;
                for (size_t i = 0; i < nt; ++i) mean += r[i] / nt;
                for (size_t i = 0; i < nt; ++i) var += (r[i] - mean) * (r[i] - mean) / nt;
                const float dev = sqrtf(var) + 1e-9f;
                // Al leer un trozo atiende al siguiente: el que manda es el de antes.
                for (size_t i = 0; i < pieces.size(); ++i) out[i * frames + t] += (r[head.size() - 1 + i] - mean) / dev / nh;
            }
        }
        const int32_t top[3] = { w.from, int32_t(pieces.size()), frames };
        put(top, sizeof top);
        put(pieces.data(), pieces.size() * sizeof(Piece));
        put(out.data(), out.size() * sizeof(float));
        // Cuánto arranca la voz en cada instante: lo que sube la energía entre 200 y 4.000 Hz, cada banda por su cuenta.
        std::vector<float> rise(frames, 0.0f);
        const auto & mel = st->mel;
        const int low = 5, high = std::min(62, mel.n_mel);
        for (int t = 0; t < frames; ++t) {
            const int x = t * 2;
            if (x < 3 || x + 3 >= mel.n_len) continue;
            for (int b = low; b < high; ++b) {
                const float * m = mel.data.data() + size_t(b) * mel.n_len;
                rise[t] += std::max(0.0f, (m[x] + m[x + 1] + m[x + 2]) - (m[x - 1] + m[x - 2] + m[x - 3])) / 3;
            }
        }
        put(rise.data(), rise.size() * sizeof(float));
        fflush(stdout);
    }
    fflush(stdout);
    _exit(0); // sin recoger: Windows lo devuelve todo de golpe
}
