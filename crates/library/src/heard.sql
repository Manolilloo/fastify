-- Letras con el tiempo de cada palabra sacado de escuchar la canción.
CREATE TABLE lyrics_heard (
  recording_id INTEGER PRIMARY KEY REFERENCES recording(id) ON DELETE CASCADE,
  key TEXT NOT NULL,                -- de qué letra salió: si cambia, ya no vale
  data TEXT                         -- NULL: se escuchó y no mejora la que había
);
