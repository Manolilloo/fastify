"""yt-dlp dentro de la app. Recibe el número de un vídeo y devuelve su ficha en JSON, o el error como texto."""

import json
import sys

KEEP = ("url", "protocol", "is_live", "http_headers", "filesize", "duration", "ext", "acodec", "abr", "available_at")
cache = None


def prepara(folder, cache_dir):
    global cache
    cache = cache_dir
    sys.path.insert(0, folder)


def version():
    from yt_dlp.version import __version__

    return __version__


class Registro:
    """Lo que cuenta yt-dlp va al registro de Android, sin enlaces."""

    def debug(self, m):
        if "http" not in m:
            print("yt-dlp", m[:300])

    info = warning = error = debug


def abre(video, formato):
    import yt_dlp

    # Lo mismo que se le pide al programa en Windows (`crates/sources/src/ytdlp.rs`).
    opciones = {
        "format": formato,
        "noplaylist": True,
        "verbose": True,
        "logger": Registro(),
        "socket_timeout": 10,
        "retries": 1,
        "extractor_retries": 1,
        "js_runtimes": {},
        "cachedir": cache,
    }
    try:
        with yt_dlp.YoutubeDL(opciones) as y:
            ficha = y.extract_info("https://music.youtube.com/watch?v=" + video, download=False)
        return json.dumps({k: ficha.get(k) for k in KEEP})
    except Exception as e:
        texto = str(e)
        return texto if "ERROR" in texto else "ERROR: " + texto
