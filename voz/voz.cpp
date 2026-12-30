// El oído fino de Fastify: aparta la voz de la música y dice qué sonido se canta en cada instante.
// Va en la gráfica (DirectML) y en un programa aparte, para que al acabar se devuelva toda su memoria.
//
//   fastify-voz <carpeta de modelos> <wav de 44,1 kHz, 16 bits, estéreo> <voz.wav, 16 kHz mono> <sonidos> [solape]
//
// «sonidos»: instantes y clases (enteros de 32 bits) y, por instante de 20 ms, el logaritmo de lo probable de cada
// clase (decimales de 32 bits). Por la salida, el progreso: un número de 0 a 100 por línea.
// Si el wav es de 16 kHz mono se da por apartada la voz. Con VOZ_PEQUENA=1 se usa la gráfica que menos gasta, para probar.
#include "dml_provider_factory.h"
#include "onnxruntime_cxx_api.h"

#include <windows.h>

#include <algorithm>
#include <chrono>
#include <cmath>
#include <complex>
#include <cstdint>
#include <cstdio>
#include <immintrin.h>
#include <memory>
#include <string>
#include <vector>

using std::vector;
using C = std::complex<float>;
static constexpr float PI = 3.14159265358979323846f;
// Los del modelo que aparta la voz.
static constexpr int N = 2048, HOP = 441, BINS = N / 2 + 1, FRAMES = 801, CHUNK = HOP * (FRAMES - 1), FADE = CHUNK / 10;
// Los del que reconoce los sonidos: trozos de 20 s que se pisan, y una casilla cada 20 ms.
static constexpr int RATE = 16000, STEP = 320, PIECE = 1000 * STEP + 80, EDGE = 100;

static void fail(const char * why) { fprintf(stderr, "%s\n", why); fflush(stderr); _exit(1); }

static vector<uint8_t> read_all(const std::wstring & path) {
    FILE * f = _wfopen(path.c_str(), L"rb");
    if (!f) fail("no se puede leer");
    _fseeki64(f, 0, SEEK_END);
    vector<uint8_t> v(size_t(_ftelli64(f)));
    _fseeki64(f, 0, SEEK_SET);
    if (fread(v.data(), 1, v.size(), f) != v.size()) fail("lectura cortada");
    fclose(f);
    return v;
}
static void write_all(const std::wstring & path, const void * a, size_t an, const void * b, size_t bn) {
    FILE * f = _wfopen(path.c_str(), L"wb");
    if (!f || fwrite(a, 1, an, f) != an || fwrite(b, 1, bn, f) != bn || fclose(f)) fail("no se puede guardar");
}

// Transformada rápida de N puntos, en el sitio.
struct Fft {
    vector<C> w; vector<int> rev; vector<float> hann;
    Fft() : w(N / 2), rev(N), hann(N) {
        for (int i = 0; i < N / 2; ++i) w[i] = std::polar(1.0f, -2 * PI * i / N);
        for (int i = 0, bits = 11; i < N; ++i) { int r = 0; for (int b = 0; b < bits; ++b) r |= ((i >> b) & 1) << (bits - 1 - b); rev[i] = r; }
        for (int i = 0; i < N; ++i) hann[i] = 0.5f - 0.5f * cosf(2 * PI * i / N);
    }
    void run(C * x) const {
        for (int i = 0; i < N; ++i) if (i < rev[i]) std::swap(x[i], x[rev[i]]);
        for (int len = 2; len <= N; len <<= 1) {
            const int half = len / 2, jump = N / len;
            for (int i = 0; i < N; i += len) {
                for (int k = 0; k < half; ++k) {
                    const C a = x[i + k], q = x[i + k + half], t = w[k * jump];
                    const C b(q.real() * t.real() - q.imag() * t.imag(), q.real() * t.imag() + q.imag() * t.real());
                    x[i + k] = a + b; x[i + k + half] = a - b;
                }
            }
        }
    }
};
static const Fft FFT;

static void half(const float * in, uint16_t * out, size_t n) {
    size_t i = 0;
    for (; i + 8 <= n; i += 8) _mm_storeu_si128((__m128i *) (out + i), _mm256_cvtps_ph(_mm256_loadu_ps(in + i), 0));
    for (; i < n; ++i) out[i] = uint16_t(_mm_extract_epi16(_mm_cvtps_ph(_mm_set_ss(in[i]), 0), 0));
}
static void whole(const uint16_t * in, float * out, size_t n) {
    size_t i = 0;
    for (; i + 8 <= n; i += 8) _mm256_storeu_ps(out + i, _mm256_cvtph_ps(_mm_loadu_si128((const __m128i *) (in + i))));
    for (; i < n; ++i) out[i] = _mm_cvtss_f32(_mm_cvtph_ps(_mm_cvtsi32_si128(in[i])));
}

struct Net {
    Ort::Session s{ nullptr };
    std::string in, out;
    Net(Ort::Env & env, const std::wstring & file) {
        Ort::SessionOptions o;
        o.DisableMemPattern();
        o.SetExecutionMode(ORT_SEQUENTIAL);
        const OrtDmlApi * dml = nullptr;
        Ort::ThrowOnError(Ort::GetApi().GetExecutionProviderApi("DML", ORT_API_VERSION, (const void **) &dml));
        OrtDmlDeviceOptions d{ getenv("VOZ_PEQUENA") ? MinimumPower : HighPerformance, Gpu };
        Ort::ThrowOnError(dml->SessionOptionsAppendExecutionProvider_DML2(o, &d));
        s = Ort::Session(env, file.c_str(), o);
        Ort::AllocatorWithDefaultOptions a;
        in = s.GetInputNameAllocated(0, a).get(); out = s.GetOutputNameAllocated(0, a).get();
    }
    // Entra y sale en decimales de 16 bits, los de los modelos.
    void run(vector<uint16_t> & x, const vector<int64_t> & shape, vector<float> & y) {
        const auto m = Ort::MemoryInfo::CreateCpu(OrtArenaAllocator, OrtMemTypeDefault);
        Ort::Value v = Ort::Value::CreateTensor(m, x.data(), x.size() * 2, shape.data(), shape.size(), ONNX_TENSOR_ELEMENT_DATA_TYPE_FLOAT16);
        const char *i = in.c_str(), *o = out.c_str();
        auto r = s.Run(Ort::RunOptions{ nullptr }, &i, &v, 1, &o, 1);
        const size_t n = r[0].GetTensorTypeAndShapeInfo().GetElementCount();
        y.resize(n);
        whole((const uint16_t *) r[0].GetTensorRawData(), y.data(), n);
    }
};

// Qué frecuencias mira cada banda: las mismas del entrenamiento, con la escala mel de Slaney.
static vector<int> bands() {
    constexpr int M = 60; constexpr double SR = 44100;
    const auto mel = [](double f) { return f < 1000 ? f / (200.0 / 3) : 15 + log(f / 1000) / (log(6.4) / 27); };
    const auto hz = [](double m) { return m < 15 ? m * (200.0 / 3) : 1000 * exp((log(6.4) / 27) * (m - 15)); };
    vector<double> f(M + 2);
    for (int i = 0; i < M + 2; ++i) f[i] = hz(mel(SR / 2) * i / (M + 1));
    vector<int> out;
    for (int b = 0; b < M; ++b) {
        for (int k = 0; k < BINS; ++k) {
            const double x = SR * k / N, w = std::min((x - f[b]) / (f[b + 1] - f[b]), (f[b + 2] - x) / (f[b + 2] - f[b + 1]));
            if (float(w) > 0 || (b == 0 && k == 0) || (b == M - 1 && k == BINS - 1)) out.push_back(k);
        }
    }
    return out;
}

static int shown = -1;
static void tell(double p) { const int v = std::min(100, int(p)); if (v > shown) { shown = v; printf("%d\n", v); fflush(stdout); } }

// Aparta la voz: devuelve una sola pista a 44,1 kHz.
static vector<float> voice(Ort::Env & env, const std::wstring & dir, const vector<float> (&song)[2], int step) {
    Net net(env, dir + L"\\voz.onnx");
    const auto band = bands();
    vector<float> times(BINS, 0);
    for (int k : band) times[k] += 1;
    const int border = CHUNK - step, len = int(song[0].size());
    const bool pad = len > 2 * border && border > 0;
    const int off = pad ? border : 0, total = len + 2 * off;
    const auto at = [&](int c, int i) { i -= off; if (i < 0) i = -i; if (i >= len) i = 2 * len - 2 - i; return song[c][size_t(i)]; };
    vector<float> out(total, 0), sum(total, 0), part[2], x(size_t(2050) * FRAMES * 2), y, wave(CHUNK + N), norm(CHUNK + N, 0);
    vector<uint16_t> x16(x.size());
    vector<C> spec[2] = { vector<C>(size_t(FRAMES) * BINS), vector<C>(size_t(FRAMES) * BINS) }, mix(size_t(FRAMES) * BINS), b(N);
    for (int t = 0; t < FRAMES; ++t) for (int i = 0; i < N; ++i) norm[size_t(t) * HOP + i] += FFT.hann[i] * FFT.hann[i];
    const vector<int64_t> shape = { 1, 2050, FRAMES, 2 };
    for (int from = 0; from < total; from += step) {
        const int n = std::min(CHUNK, total - from);
        for (int c = 0; c < 2; ++c) {
            part[c].assign(CHUNK + N, 0);
            float * p = part[c].data() + N / 2;
            for (int i = 0; i < n; ++i) p[i] = at(c, from + i);
            if (n < CHUNK && n > CHUNK / 2 + 1) for (int i = n; i < CHUNK; ++i) p[i] = p[2 * n - 2 - i];
            for (int i = 1; i <= N / 2; ++i) { p[-i] = p[i]; p[CHUNK - 1 + i] = p[CHUNK - 1 - i]; }
        }
        // Las dos pistas en una sola transformada: una va en la parte real y la otra en la imaginaria.
        for (int t = 0; t < FRAMES; ++t) {
            const float *l = part[0].data() + size_t(t) * HOP, *r = part[1].data() + size_t(t) * HOP;
            for (int i = 0; i < N; ++i) b[i] = C(l[i] * FFT.hann[i], r[i] * FFT.hann[i]);
            FFT.run(b.data());
            for (int k = 0; k < BINS; ++k) {
                const C a = b[k], z = std::conj(b[(N - k) % N]), s = (a + z) * 0.5f, d = (a - z) * 0.5f, e(d.imag(), -d.real());
                spec[0][size_t(t) * BINS + k] = s; spec[1][size_t(t) * BINS + k] = e;
                float * q = x.data() + (size_t(2 * k) * FRAMES + t) * 2;
                q[0] = s.real(); q[1] = s.imag(); q[size_t(FRAMES) * 2] = e.real(); q[size_t(FRAMES) * 2 + 1] = e.imag();
            }
        }
        half(x.data(), x16.data(), x.size());
        net.run(x16, shape, y);
        if (y.size() != band.size() * 2 * FRAMES * 2) fail("el modelo no cuadra");
        std::fill(mix.begin(), mix.end(), C(0, 0));
        for (size_t i = 0; i < band.size(); ++i) {
            const int k = band[i];
            for (int c = 0; c < 2; ++c) {
                const float * m = y.data() + (i * 2 + c) * FRAMES * 2;
                const float g = 0.5f / times[k];
                for (int t = 0; t < FRAMES; ++t) {
                    const C s = spec[c][size_t(t) * BINS + k]; const float re = m[2 * t] * g, im = m[2 * t + 1] * g;
                    mix[size_t(t) * BINS + k] += C(s.real() * re - s.imag() * im, s.real() * im + s.imag() * re);
                }
            }
        }
        // De vuelta a sonido, de dos en dos instantes.
        std::fill(wave.begin(), wave.end(), 0.0f);
        for (int t = 0; t < FRAMES; t += 2) {
            const C *p = mix.data() + size_t(t) * BINS, *q = t + 1 < FRAMES ? p + BINS : nullptr;
            const auto real_ends = [](const C * v, int k) { return k == 0 || k == N / 2 ? C(v[k].real(), 0) : v[k]; };
            for (int k = 0; k < BINS; ++k) {
                const C a = real_ends(p, k), z = q ? real_ends(q, k) : C(0, 0), i(-z.imag(), z.real());
                b[k] = std::conj(a + i);
                if (k > 0 && k < N / 2) b[N - k] = std::conj(std::conj(a) + C(z.imag(), z.real()));
            }
            FFT.run(b.data());
            float *u = wave.data() + size_t(t) * HOP, *v = u + HOP;
            for (int i = 0; i < N; ++i) { u[i] += b[i].real() * FFT.hann[i] / N; if (q) v[i] -= b[i].imag() * FFT.hann[i] / N; }
        }
        for (int i = 0; i < n; ++i) {
            float g = 1;
            if (i < FADE && from > 0) g = float(i) / (FADE - 1);
            if (i >= CHUNK - FADE && from + CHUNK < total) g *= float(CHUNK - 1 - i) / (FADE - 1);
            out[from + i] += wave[N / 2 + i] / norm[N / 2 + i] * g; sum[from + i] += g;
        }
        tell(90.0 * std::min(total, from + step) / total);
        if (from + CHUNK >= total && step == CHUNK) break;
    }
    vector<float> v(len);
    for (int i = 0; i < len; ++i) v[i] = sum[off + i] > 0 ? out[off + i] / sum[off + i] : 0;
    return v;
}

// De 44,1 a 16 kHz, con un filtro que quita lo que no cabe.
static vector<float> slower(const vector<float> & x) {
    constexpr int FROM = 441, TO = 160; constexpr double base = TO * 0.99, wide = 6;
    const int w = int(ceil(wide * FROM / base)), len = 2 * w + FROM;
    vector<float> bank(size_t(TO) * len);
    for (int p = 0; p < TO; ++p) for (int i = 0; i < len; ++i) {
        const double t = std::clamp((double(i - w) / FROM - double(p) / TO) * base, -wide, wide), c = cos(t * PI / wide / 2), a = t * 3.14159265358979323846;
        bank[size_t(p) * len + i] = float((a == 0 ? 1 : sin(a) / a) * c * c * base / FROM);
    }
    const int64_t n = int64_t(x.size());
    vector<float> y(size_t((n * TO + FROM - 1) / FROM));
    for (size_t j = 0; j < y.size(); ++j) {
        const int64_t s = int64_t(j / TO) * FROM - w; const float * h = bank.data() + size_t(j % TO) * len; float v = 0;
        for (int i = int(std::max<int64_t>(0, -s)); i < len && s + i < n; ++i) v += x[size_t(s + i)] * h[i];
        y[j] = v;
    }
    return y;
}

static vector<float> sounds(Ort::Env & env, const std::wstring & dir, const vector<float> & v, int & classes) {
    Net net(env, dir + L"\\oye.onnx");
    const int total = int((v.size() + STEP - 1) / STEP), step = 1000 - 2 * EDGE;
    vector<float> out, x(PIECE), y;
    vector<uint16_t> x16(PIECE);
    const vector<int64_t> shape = { 1, PIECE };
    for (int done = 0; done < total;) {
        const int from = std::max(0, done - EDGE);
        double mean = 0, var = 0; int n = 0;
        for (int i = 0; i < PIECE; ++i) { const size_t k = size_t(from) * STEP + i; x[i] = k < v.size() ? v[k] : 0; if (k < v.size()) { mean += x[i]; ++n; } }
        mean /= std::max(1, n);
        for (int i = 0; i < n; ++i) var += (x[i] - mean) * (x[i] - mean);
        const float dev = float(sqrt(var / std::max(1, n - 1)) + 1e-6);
        for (int i = 0; i < n; ++i) x[i] = (x[i] - float(mean)) / dev;
        half(x.data(), x16.data(), x.size());
        net.run(x16, shape, y);
        classes = int(y.size() / 1000);
        if (classes < 2 || y.size() % 1000) fail("el modelo no cuadra");
        if (out.empty()) out.resize(size_t(total) * classes);
        const int end = std::min(total, from + 1000 - (from + 1000 < total ? EDGE : 0));
        for (int t = done; t < end; ++t) {
            const float * r = y.data() + size_t(t - from) * classes; float top = *std::max_element(r, r + classes), s = 0;
            for (int c = 0; c < classes; ++c) s += expf(r[c] - top);
            for (int c = 0; c < classes; ++c) out[size_t(t) * classes + c] = r[c] - top - logf(s);
        }
        done = end;
        tell(90 + 10.0 * done / total);
    }
    return out;
}

int wmain(int argc, wchar_t ** argv) try {
    if (argc < 5) return 2;
    SetPriorityClass(GetCurrentProcess(), BELOW_NORMAL_PRIORITY_CLASS);
    // En la gráfica, por detrás de todo: si hay un juego abierto, lo suyo va primero.
    using Prio = LONG(WINAPI *)(HANDLE, int);
    if (const auto set = (Prio) GetProcAddress(LoadLibraryW(L"gdi32.dll"), "D3DKMTSetProcessSchedulingPriorityClass")) {
        const LONG r = set(GetCurrentProcess(), 0);
        if (r) fprintf(stderr, "sin prioridad baja: %lx\n", r);
    }
    const auto wav = read_all(argv[2]);
    // libmpv deja la cabecera corta de siempre; otros programas meten cosas en medio.
    size_t at = 12, size = 0; int channels = 0, rate = 0, bits = 0;
    while (at + 8 <= wav.size()) {
        const uint32_t n = *(const uint32_t *) (wav.data() + at + 4);
        if (!memcmp(wav.data() + at, "fmt ", 4) && at + 24 <= wav.size()) { channels = *(const uint16_t *) (wav.data() + at + 10); rate = *(const int *) (wav.data() + at + 12); bits = *(const uint16_t *) (wav.data() + at + 22); }
        if (!memcmp(wav.data() + at, "data", 4)) { at += 8; size = std::min<size_t>(n, wav.size() - at); break; }
        at += 8 + size_t(n) + (n & 1);
    }
    // Una voz ya apartada: solo faltan sus sonidos.
    if (channels == 1 && rate == RATE && bits == 16 && size > 2 * RATE) {
        vector<float> v(size / 2); const int16_t * q = (const int16_t *) (wav.data() + at);
        for (size_t i = 0; i < v.size(); ++i) v[i] = q[i] / 32768.0f;
        Ort::Env env(ORT_LOGGING_LEVEL_FATAL, "voz");
        int classes = 0; const auto s = sounds(env, argv[1], v, classes);
        const int32_t top[2] = { int32_t(s.size() / classes), classes };
        write_all(argv[4], top, sizeof top, s.data(), s.size() * 4);
        fflush(stderr); _exit(0);
    }
    if (channels != 2 || rate != 44100 || bits != 16 || size < 4 * 44100) fail("ese sonido no vale");
    vector<float> song[2];
    const int16_t * p = (const int16_t *) (wav.data() + at);
    for (int c = 0; c < 2; ++c) { song[c].resize(size / 4); for (size_t i = 0; i < size / 4; ++i) song[c][i] = p[2 * i + c] / 32768.0f; }
    const int step = argc > 5 ? CHUNK / 100 * std::clamp(_wtoi(argv[5]), 40, 90) : CHUNK / 2;

    Ort::Env env(ORT_LOGGING_LEVEL_FATAL, "voz");
    const auto t0 = std::chrono::steady_clock::now();
    const auto since = [&] { return std::chrono::duration<double>(std::chrono::steady_clock::now() - t0).count(); };
    const auto v = slower(voice(env, argv[1], song, step));
    const double t1 = since();
    int classes = 0;
    const auto s = sounds(env, argv[1], v, classes);
    fprintf(stderr, "voz %.1f s, sonidos %.1f s\n", t1, since() - t1);

    vector<int16_t> pcm(v.size());
    for (size_t i = 0; i < v.size(); ++i) pcm[i] = int16_t(std::clamp(lrintf(v[i] * 32767), -32768L, 32767L));
    const uint32_t bytes = uint32_t(pcm.size() * 2);
#pragma pack(push, 1)
    struct { char a[4]; uint32_t n; char b[8]; uint32_t f; uint16_t kind, ch; uint32_t rate, per; uint16_t block, bits; char d[4]; uint32_t size; } h = { { 'R', 'I', 'F', 'F' }, bytes + 36, { 'W', 'A', 'V', 'E', 'f', 'm', 't', ' ' }, 16, 1, 1, RATE, RATE * 2, 2, 16, { 'd', 'a', 't', 'a' }, bytes };
#pragma pack(pop)
    write_all(argv[3], &h, sizeof h, pcm.data(), bytes);
    const int32_t top[2] = { int32_t(s.size() / classes), classes };
    write_all(argv[4], top, sizeof top, s.data(), s.size() * 4);
    fflush(stderr);
    _exit(0);
} catch (const std::exception & e) { fail(e.what()); }
