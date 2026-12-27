-- Pantalla de Inicio.
-- De qué lista o álbum venía cada escucha: «playlist:3» o «album:MPREb…».
ALTER TABLE history ADD COLUMN source TEXT;
CREATE INDEX history_source ON history(source, id) WHERE source IS NOT NULL;
CREATE TABLE search_history (
  id INTEGER PRIMARY KEY AUTOINCREMENT, -- el orden: lo último, el mayor
  query TEXT NOT NULL, key TEXT NOT NULL,
  recording_id INTEGER REFERENCES recording(id) ON DELETE CASCADE, -- la canción elegida
  at INTEGER NOT NULL
);
-- Ficha de los álbumes abiertos, para poder enseñarlos después.
CREATE TABLE album_card (id TEXT PRIMARY KEY, name TEXT NOT NULL, artist TEXT NOT NULL, cover TEXT) WITHOUT ROWID;
-- Color de cada portada. Las que no tienen dirección, «song:<id>».
CREATE TABLE cover_color (cover TEXT PRIMARY KEY, color TEXT NOT NULL) WITHOUT ROWID;
