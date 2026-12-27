"""Música, portadas y letras inventadas para enseñar la app sin usar nada ajeno. Necesita ffmpeg y Pillow.
Uso, dos veces: python musica-inventada.py <carpeta>
 1.ª: crea <carpeta>/musica. Se abre la app con MP_DATA=<carpeta>/datos, se añade esa carpeta en Ajustes y se sale.
 2.ª: con la app cerrada, rellena <carpeta>/datos con listas y escuchas, para que Inicio salga lleno."""
import array, json, math, random, re, sqlite3, subprocess, sys, time, wave
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter

base = Path(sys.argv[1])
music = base / "musica"
LONG = 100  # segundos por canción

# artista, disco, dibujo, colores (fondo, segundo, tercero), tono (nota MIDI), pulsos por minuto, canciones
ALBUMS = [
    ("Vera Litoral", "Verano de papel", "sol", ("#ff8a5c", "#ffd166", "#d1495b"), 57, 96, ["Verano de papel", "La última terraza", "Sal en el pelo"]),
    ("Nube de Cobre", "Luces de paso", "ondas", ("#1b1a4b", "#5e60ce", "#64dfdf"), 50, 84, ["Luces de paso", "Kilómetro cero", "Cristal y lluvia"]),
    ("坂道のひかり", "夜のパレード", "luna", ("#0f1631", "#f4e9cd", "#3d5a98"), 52, 104, ["夜のパレード", "雨上がりの駅", "小さな宇宙"]),
    ("Norte Tranquilo", "Mapas mudos", "dunas", ("#f2e8cf", "#a7c957", "#386641"), 55, 76, ["Mapas mudos", "Refugio", "Nieve en abril"]),
    ("Club Mediodía", "Fiesta en el tejado", "discos", ("#ff3d7f", "#ffe45e", "#3a0ca3"), 45, 118, ["Fiesta en el tejado", "Baila conmigo, vecina", "Neón"]),
    ("Olmo Santacruz", "Cartas sin sello", "arcos", ("#e9d8a6", "#ca6702", "#005f73"), 48, 70, ["Cartas sin sello", "Tinta azul", "Abuela cantaba"]),
    ("Paper Lanterns Dept.", "Slow Elevators", "puntos", ("#111111", "#f5f5f5", "#ef476f"), 53, 90, ["Slow Elevators", "Orange Umbrella", "Nobody's Tuesday"]),
    ("Marina Quintanar", "Jardín eléctrico", "hojas", ("#013a20", "#80ed99", "#f9c74f"), 47, 110, ["Jardín eléctrico", "Colibrí", "Raíz y rayo"]),
]
LIGHT = {"sol": "#ffb38a", "ondas": "#8f91ff", "luna": "#a9bdf0", "dunas": "#b9d77a", "discos": "#ff8fb4", "arcos": "#e9a35c", "puntos": "#f58aa0", "hojas": "#80ed99"}
SAVED = 6  # los discos siguientes no están en su biblioteca: son las sugerencias

LYRICS = {
    "Verano de papel": """Doblé la tarde en cuatro
y la guardé en el bolsillo
olía a crema y a barro
a bicicleta y a grillo

Tú dibujabas un barco
con la tinta de un helado
y el mar, que era muy pequeño
cabía entero a tu lado

Verano de papel
no te mojes todavía
que me queda por hacer
una ola y otro día

Verano de papel
si te vas, deja encendida
la bombilla del portal
y la risa de la esquina""",
    "Luces de paso": """Se enciende la autopista
como un árbol de Navidad
yo cuento las ventanas
tú me cuentas la verdad

Y vamos sin mapa
con la radio a la mitad
que las luces de paso
también saben esperar""",
    "Cartas sin sello": """Te escribo cartas sin sello
y las manda el viento norte
si te llega alguna en blanco
es que hoy me faltó el valor

Guarda las que tengan lluvia
quema las que tengan sol
que de todo lo que digo
lo mejor es el borrón""",
    "夜のパレード": """小さな町に夜が来て
窓の明かりが歌い出す
靴ひも結んで外に出た
星の行進が始まるよ

夜のパレード 手を振って
眠れない猫もついてくる
朝が来るまで歩こうか
月のかけらを分け合って""",
}


def cover(kind, colors, n):
    """Un dibujo de formas sencillas, al doble y reducido para que los bordes salgan limpios."""
    s, r = 1600, random.Random(n)
    a, b, c = colors
    im = Image.new("RGB", (s, s), a)
    d = ImageDraw.Draw(im)
    ball = lambda x, y, q, f: d.ellipse((x - q, y - q, x + q, y + q), fill=f)
    if kind == "sol":
        ball(800, 720, 430, b)
        for i in range(7):
            d.rectangle((0, 900 + i * 105, s, 925 + i * 105 + i * 11), fill=c)
    elif kind == "ondas":
        for i in range(12):
            y = 260 + i * 110
            pts = [(x, y + 90 * math.sin(x / 210 + i * 0.55)) for x in range(-20, s + 40, 20)]
            d.line(pts, fill=b if i % 3 else c, width=26 + i * 3, joint="curve")
    elif kind == "luna":
        for _ in range(90):
            ball(r.randrange(s), r.randrange(1100), r.choice([3, 4, 7]), b)
        ball(1040, 560, 310, b)
        ball(1160, 500, 280, a)
        for i, h in enumerate([260, 420, 330, 520, 300, 390, 240]):
            d.rectangle((i * 235, s - h, i * 235 + 205, s), fill=c)
            for k in range(3):
                d.rectangle((i * 235 + 40 + k * 50, s - h + 50, i * 235 + 65 + k * 50, s - h + 90), fill=b if (i + k) % 3 else a)
    elif kind == "dunas":
        ball(1130, 440, 190, "#e76f51")
        for i, f in enumerate([b, "#6a994e", c]):
            d.polygon([(0, s)] + [(x, 850 + i * 220 + 130 * math.sin(x / 330 + i * 2.1)) for x in range(0, s + 20, 20)] + [(s, s)], fill=f)
    elif kind == "discos":
        for i, q in enumerate([660, 520, 390, 270, 150, 50]):
            ball(620 + i * 60, 900 - i * 45, q, (b, c, a)[i % 3])
    elif kind == "arcos":
        for i, q in enumerate([700, 570, 440, 310, 180]):
            f = (b, a, c)[i % 3]
            d.pieslice((800 - q, 1150 - q, 800 + q, 1150 + q), 180, 360, fill=f)
            d.rectangle((800 - q, 1149, 800 + q, s), fill=f)
    elif kind == "puntos":
        for y in range(9):
            for x in range(9):
                far = math.hypot(x - 5.4, y - 3.2)
                ball(160 + x * 160, 160 + y * 160, max(9, 74 - far * 11), c if (x, y) == (5, 3) else b)
    else:
        for i in range(16):
            leaf = Image.new("L", (s, s), 0)
            q = ImageDraw.Draw(leaf)
            q.ellipse((730, 150, 870, 800), fill=255)
            im.paste(Image.new("RGB", (s, s), b if i % 4 else c), (0, 0), leaf.rotate(i * 22.5, center=(800, 800)))
        ball(800, 800, 120, a)
    return im.resize((800, 800), Image.LANCZOS).filter(ImageFilter.SHARPEN)


def loop(path, key, bpm, n):
    """Cuatro compases que se repiten: acorde, bajo, arpegio y un bombo suave."""
    rate, beat = 22050, 60 / bpm
    r = random.Random(n)
    chords = [[(0, 4, 7), (-3, 0, 4), (5, 9, 12), (7, 11, 14)], [(0, 3, 7), (-4, 0, 3), (3, 7, 10), (-2, 2, 5)]][n % 2]
    r.shuffle(chords)
    total = int(rate * beat * 16)
    out = array.array("f", bytes(4 * total))
    tune = lambda m: 440 * 2 ** ((m - 69) / 12)

    def note(at, f, vol, fade, length):
        i0 = int(at * rate)
        for i in range(min(int(length * rate), total)):
            t = i / rate
            out[(i0 + i) % total] += vol * min(1, t * 90) * math.exp(-t * fade) * (math.sin(6.2832 * f * t) + 0.3 * math.sin(12.5664 * f * t))

    for bar, ch in enumerate(chords):
        at = bar * 4 * beat
        for m in ch:
            note(at, tune(key + 12 + m), 0.09, 0.7, 4 * beat)
        for b in range(4):
            note(at + b * beat, tune(key - 12 + ch[0]), 0.2, 4, beat)
            note(at + b * beat, 52, 0.28, 16, 0.25)
            for h in range(2):
                note(at + (b + h / 2) * beat, tune(key + 24 + r.choice(ch)), 0.1, 6, beat)
    top = max(map(abs, out))
    with wave.open(str(path), "wb") as w:
        w.setparams((1, 2, rate, 0, "NONE", ""))
        w.writeframes(array.array("h", (int(v / top * 20000) for v in out)).tobytes())


def lrc(text, by_word):
    """Reparte los versos por la canción. `by_word` pone también el tiempo de cada palabra."""
    lines = text.split("\n")
    step = (LONG - 14) / len(lines)
    mark = lambda t: f"{int(t // 60):02d}:{t % 60:05.2f}"
    out = []
    for i, line in enumerate(lines):
        t = 6 + i * step
        if not (by_word and line):
            out.append(f"[{mark(t)}]{line}")
            continue
        words, sung = line.split(), step * 0.86
        size = sum(len(w) + 2 for w in words)
        row = f"[{mark(t)}]"
        for w in words:
            row += f"<{mark(t)}>{w} "
            t += sung * (len(w) + 2) / size
        out.append(f"{row.rstrip()}<{mark(t)}>")
    return "\n".join(out)


def album(k):
    artist, name, kind, colors, key, bpm, songs = ALBUMS[k]
    folder = music / artist.rstrip(".") / name
    folder.mkdir(parents=True, exist_ok=True)
    art = folder / "portada.jpg"
    cover(kind, colors, k).save(art, quality=93)
    for i, title in enumerate(songs):
        raw = folder / f"{i}.wav"
        loop(raw, key + i * 2, bpm + i * 4, k * 3 + i)
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-stream_loop", "-1", "-i", raw, "-i", art, "-map", "0:a", "-map", "1:v", "-t", str(LONG),
                        "-af", f"aecho=.8:.6:60|140:.25|.18,afade=t=out:st={LONG - 4}:d=4", "-ar", "44100", "-c:a", "libmp3lame", "-q:a", "3", "-c:v", "copy", "-id3v2_version", "3",
                        "-metadata", f"title={title}", "-metadata", f"artist={artist}", "-metadata", f"album={name}", "-metadata", f"track={i + 1}",
                        "-disposition:v", "attached_pic", folder / f"{i + 1:02d} {title}.mp3"], check=True)
        raw.unlink()
        if title in LYRICS:
            (folder / f"{i + 1:02d} {title}.lrc").write_text(lrc(LYRICS[title], title == "Verano de papel"), encoding="utf8")


def fill(file):
    db = sqlite3.connect(file)
    ids = {t: i for i, t in db.execute("SELECT r.id, r.title FROM recording r JOIN source_ref s ON s.recording_id = r.id WHERE s.source = 'local'")}
    missing = [t for a in ALBUMS for t in a[6] if t not in ids]
    if missing:
        sys.exit(f"Añade antes {music} en Ajustes › Espacio y carpetas (faltan {len(missing)} canciones).")
    now, r = int(time.time()), random.Random(4)
    mine = [ids[t] for a in ALBUMS[:SAVED] for t in a[6]]
    first = [ids[a[6][0]] for a in ALBUMS]
    new = [(a, t) for a in ALBUMS[SAVED:] for t in a[6]]
    for table in ("history", "playlist_item", "playlist", "search_history"):
        db.execute(f"DELETE FROM {table}")
    for n, (name, songs) in enumerate([("Para cocinar", mine[::2]), ("De noche", mine[3:9] + mine[15:]), ("Domingo", mine[9:] + mine[:3]), ("En la furgoneta", mine[1::3])], 1):
        db.execute("INSERT INTO playlist VALUES (?, ?, ?, NULL)", (n, name, now - n * 9000))
        for i, s in enumerate(songs, 1):
            db.execute("INSERT INTO playlist_item(playlist_id, position, recording_id) VALUES (?, ?, ?)", (n, i * 1024, s))
    for n in range(120):
        s = mine[int(len(mine) * r.random() ** 1.7)]
        db.execute("INSERT INTO history(recording_id, at, played_ms, source) VALUES (?, ?, 95000, ?)", (s, now - (120 - n) * 14000, r.choice([None, None, None, "playlist:1", "playlist:2", "playlist:3", "playlist:4"])))
    for i, s in enumerate(mine):
        db.execute("UPDATE recording SET liked_at = ?, saved_at = ? WHERE id = ?", (now - i * 5000 if i % 3 == 0 else None, now - i * 7000, s))
    for q, s in [("verano", first[0]), ("noche", first[2]), ("cartas", first[5]), ("luces de paso", first[1])]:
        db.execute("INSERT INTO search_history(query, key, recording_id, at) VALUES (?, ?, ?, ?)", (q, q, s, now - 5000))
    # Las sugerencias, con fecha de ahora: durante ocho horas Inicio no sale a pedir otras a la red.
    version = int(re.search(r"const VERSION: u32 = (\d+)", (Path(__file__).parent.parent / "crates/engine/src/home.rs").read_text("utf8"))[1])
    track = lambda a, t: {"title": t, "artists": [{"name": a[0], "id": None}], "album": {"name": a[1], "id": None}, "duration_ms": LONG * 1000, "isrc": None,
                          "cover": f"http://cover.localhost/{ids[t]}", "video": False,
                          "source": {"source": "local", "id": db.execute("SELECT ext_id FROM source_ref WHERE recording_id = ?", (ids[t],)).fetchone()[0]}}
    because = lambda k: {"id": first[k], "title": ALBUMS[k][6][0], "artist": ALBUMS[k][0]}
    items = [{"track": track(a, t), "because": because(0), "color": None} for a, t in new]
    mixes = []
    for n, name in enumerate(["Tu mezcla", "Mezcla de Nube de Cobre", "Mezcla de 坂道のひかり", "Mezcla de Club Mediodía", "Mezcla de Olmo Santacruz"]):
        some = [ALBUMS[(n * 3 + k * 5) % len(ALBUMS)] for k in range(len(ALBUMS))]
        tracks = [track(a, a[6][(n + k) % 3]) for k, a in enumerate(some)]
        mixes.append({"id": f"inventada:{n}", "title": name, "subtitle": ", ".join(a[0] for a in some[:4]), "covers": [t["cover"] for t in tracks[:4]], "tracks": tracks})
    saved = {"at": now, "seeds": first[:SAVED], "items": items, "shown": [], "version": version, "artists": [], "stock": {"mixes": mixes}}
    for a in ALBUMS:
        for t in a[6]:
            db.execute("INSERT OR REPLACE INTO cover_color VALUES (?, ?)", (f"http://cover.localhost/{ids[t]}", LIGHT[a[2]]))
    for _, t in new:
        db.execute("UPDATE recording SET saved_at = NULL, liked_at = NULL WHERE id = ?", (ids[t],))
    db.execute("INSERT OR REPLACE INTO setting VALUES ('suggestions', ?)", (json.dumps(saved, ensure_ascii=False),))
    db.commit()
    print("Biblioteca lista:", len(mine), "canciones suyas y", len(new), "sugeridas")


if (base / "datos/biblioteca.db").exists():
    fill(base / "datos/biblioteca.db")
else:
    with ThreadPoolExecutor(4) as pool:
        list(pool.map(album, range(len(ALBUMS))))
    print(f"Hecha en {music}. Ahora abre la app con MP_DATA={base / 'datos'}, añade esa carpeta en Ajustes, sal y vuelve a pasar esto.")
