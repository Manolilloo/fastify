"""Rellena una biblioteca recién creada con datos inventados, para medir con mucho dentro.
Uso: python biblioteca-grande.py <carpeta con biblioteca.db> [canciones] [escuchas]"""
import json, random, sqlite3, sys, time
from pathlib import Path

folder = Path(sys.argv[1])
songs, plays = (int(x) for x in (sys.argv[2:] + ["8000", "30000"][len(sys.argv) - 2 :]))
rnd = random.Random(7)
db = sqlite3.connect(folder / "biblioteca.db")
assert db.execute("SELECT count(*) FROM recording").fetchone()[0] == 0, "solo sobre una biblioteca vacía"
now = int(time.time())
words = "noche luna fuego river light silent ghost 夜 花 光 love never midnight dream 바람 mar sol heart road blue".split()
artists = [f"{rnd.choice(words).title()} {rnd.choice(words).title()} {i}" for i in range(900)]
vid = lambda i: f"v{i:010d}"
cover = lambda i: f"https://lh3.googleusercontent.com/p{i // 9:07d}{'x' * 60}=w544-h544-l90-rj"
lyric = json.dumps(
    {"sync": "line", "language": "ja", "instrumental": False,
     "lines": [{"start_ms": n * 4000, "end_ms": None, "text": f"línea inventada número {n} 夜の光", "words": [], "extra": None} for n in range(60)]},
    ensure_ascii=False)
for i in range(1, songs + 1):
    title = f"{rnd.choice(words)} {rnd.choice(words)} {i}"
    a = [{"name": artists[(i // 9) % 900], "id": f"UC{(i // 9) % 900:022d}"}]
    album = f"Álbum {i // 9}"
    key = f"{title} {a[0]['name']} album {i // 9}".lower()
    at = now - (songs - i) * 3000
    db.execute("INSERT INTO recording VALUES (?,?,?,?,?,?,?,?,0,?,?,?)",
               (i, title, json.dumps(a, ensure_ascii=False), album, f"MPREb{i // 9:012d}", rnd.randrange(120_000, 300_000),
                None, cover(i), key, at, at if i % 6 == 0 else None))
    db.execute("INSERT INTO source_ref(source, ext_id, recording_id) VALUES ('youtube', ?, ?)", (vid(i), i))
    if i % 3 == 0:
        db.execute("INSERT INTO lyrics VALUES (?, 'lrclib', '1', ?, 0, ?)", (i, lyric, now))
for p in range(1, 31):
    db.execute("INSERT INTO playlist VALUES (?, ?, ?, NULL)", (p, f"Lista {p}", now))
    for n in range(1000 if p == 1 else 100):
        db.execute("INSERT INTO playlist_item(playlist_id, position, recording_id) VALUES (?, ?, ?)", (p, (n + 1) * 1024, rnd.randrange(1, songs)))
for n in range(plays):
    # Unas pocas suenan mucho y el resto casi nada, como en la vida.
    s = min(songs, 1 + int(songs * rnd.random() ** 3))
    source = [None, None, f"playlist:{rnd.randrange(1, 31)}", f"album:MPREb{s // 9:012d}"][n % 4]
    db.execute("INSERT INTO history(recording_id, at, played_ms, source) VALUES (?, ?, 180000, ?)", (s, now - (plays - n) * 1500, source))
for i in range(0, songs // 9 + 1):
    db.execute("INSERT OR IGNORE INTO cover_color VALUES (?, '#88aadd')", (cover(i * 9),))
    db.execute("INSERT OR IGNORE INTO album_card VALUES (?, ?, ?, ?)", (f"MPREb{i:012d}", f"Álbum {i}", artists[i % 900], cover(i * 9)))
(folder / "descargas").mkdir(exist_ok=True)
for i in range(1, songs, 20):
    (folder / "descargas" / f"{vid(i)}.audio").write_bytes(b"x" * 100)
    db.execute("INSERT INTO download(recording_id, ext_id, state, bytes, size, extras) VALUES (?, ?, 'done', 100, 100, 1)", (i, vid(i)))
# Sugerencias recientes: así el Inicio no sale a pedirlas a la red mientras se mide.
track = lambda i: {"title": f"Nueva {i}", "artists": [{"name": artists[i], "id": None}], "album": None, "duration_ms": 200_000, "isrc": None,
                   "cover": cover(i * 9), "source": {"source": "youtube", "id": f"s{i:010d}"}, "video": False}
because = {"id": songs, "title": "Una de las suyas", "artist": artists[0]}
saved = {"at": now, "seeds": [1, 2, 3, 4], "items": [{"track": track(i), "because": because, "color": None} for i in range(30)], "shown": []}
db.execute("INSERT INTO setting VALUES ('suggestions', ?)", (json.dumps(saved, ensure_ascii=False),))
db.commit()
print(songs, "canciones,", plays, "escuchas")
