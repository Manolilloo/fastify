-- Las listas apuntan a la grabación, no a la fuente: si YouTube borra un vídeo, la lista sigue viva.
CREATE TABLE recording (
  id INTEGER PRIMARY KEY,
  title TEXT NOT NULL,
  artists TEXT NOT NULL,            -- JSON [{name,id}]
  album TEXT, album_id TEXT,
  duration_ms INTEGER, isrc TEXT, cover TEXT,
  video INTEGER NOT NULL DEFAULT 0,
  key TEXT NOT NULL,                -- título y artistas normalizados, para buscar
  saved_at INTEGER,                 -- NULL: solo ha sonado, no está en la biblioteca
  liked_at INTEGER
);
CREATE INDEX recording_saved ON recording(saved_at) WHERE saved_at IS NOT NULL;
CREATE INDEX recording_liked ON recording(liked_at) WHERE liked_at IS NOT NULL;
CREATE INDEX recording_isrc ON recording(isrc) WHERE isrc IS NOT NULL;

CREATE TABLE source_ref (
  source TEXT NOT NULL, ext_id TEXT NOT NULL,
  recording_id INTEGER NOT NULL REFERENCES recording(id) ON DELETE CASCADE,
  available INTEGER NOT NULL DEFAULT 1,
  modified INTEGER,                 -- solo archivos: para no releerlos si no cambian
  PRIMARY KEY (source, ext_id)
) WITHOUT ROWID;
CREATE INDEX source_recording ON source_ref(recording_id);

-- Lo que el usuario corrige a mano. Ninguna actualización lo toca.
CREATE TABLE correction (
  recording_id INTEGER NOT NULL REFERENCES recording(id) ON DELETE CASCADE,
  field TEXT NOT NULL, value TEXT NOT NULL,
  PRIMARY KEY (recording_id, field)
) WITHOUT ROWID;

CREATE TABLE playlist (
  id INTEGER PRIMARY KEY, name TEXT NOT NULL, created_at INTEGER NOT NULL,
  origin TEXT                       -- enlace del que se importó, para poder ponerla al día
);
CREATE TABLE playlist_item (
  id INTEGER PRIMARY KEY,
  playlist_id INTEGER NOT NULL REFERENCES playlist(id) ON DELETE CASCADE,
  position INTEGER NOT NULL,        -- con huecos, para insertar sin renumerar
  recording_id INTEGER NOT NULL REFERENCES recording(id)
);
CREATE INDEX playlist_order ON playlist_item(playlist_id, position);

-- Canciones de una importación. Sobrevive a un cierre: se sigue por donde iba.
CREATE TABLE import_item (
  id INTEGER PRIMARY KEY,
  playlist_id INTEGER NOT NULL REFERENCES playlist(id) ON DELETE CASCADE,
  position INTEGER NOT NULL,
  entry TEXT NOT NULL,              -- lo que venía en el archivo
  state TEXT NOT NULL DEFAULT 'pending', -- pending | review | missing | done | dismissed
  candidates TEXT
);
CREATE INDEX import_state ON import_item(state, playlist_id, position);

CREATE TABLE history (
  id INTEGER PRIMARY KEY,
  recording_id INTEGER NOT NULL REFERENCES recording(id) ON DELETE CASCADE,
  at INTEGER NOT NULL, played_ms INTEGER NOT NULL
);
CREATE INDEX history_at ON history(at);
CREATE INDEX history_recording ON history(recording_id);

CREATE TABLE lyrics (
  recording_id INTEGER PRIMARY KEY REFERENCES recording(id) ON DELETE CASCADE,
  source TEXT NOT NULL,             -- lrclib | archivo | mano | ninguna
  ext_id TEXT, data TEXT,           -- data NULL: se buscó y no hay
  chosen INTEGER NOT NULL DEFAULT 0, -- elegida o escrita por el usuario
  fetched_at INTEGER NOT NULL
);
-- Aparte de la letra: cambiar de letra no borra el ajuste.
CREATE TABLE lyrics_offset (
  recording_id INTEGER PRIMARY KEY REFERENCES recording(id) ON DELETE CASCADE, ms INTEGER NOT NULL
);
CREATE TABLE reading_fix (
  recording_id INTEGER NOT NULL REFERENCES recording(id) ON DELETE CASCADE,
  text TEXT NOT NULL, reading TEXT NOT NULL,
  PRIMARY KEY (recording_id, text)
) WITHOUT ROWID;

CREATE TABLE artist_ids (name TEXT PRIMARY KEY, ids TEXT NOT NULL) WITHOUT ROWID;
CREATE TABLE setting (key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
