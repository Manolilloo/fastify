-- Canciones guardadas para escuchar sin conexión. No es la caché: aquí no se borra nada solo.
CREATE TABLE download (
  id INTEGER PRIMARY KEY AUTOINCREMENT, -- sin reutilizar: distingue una petición cancelada de otra nueva
  recording_id INTEGER NOT NULL UNIQUE REFERENCES recording(id) ON DELETE CASCADE,
  ext_id TEXT,                      -- vídeo del que sale; da nombre a los archivos
  state TEXT NOT NULL DEFAULT 'queued', -- queued | done | failed
  bytes INTEGER NOT NULL DEFAULT 0, -- lo que ya está a salvo en el disco
  size INTEGER, error TEXT,
  hash TEXT,                        -- SHA-256 del archivo entero, para saber si se ha dañado
  extras INTEGER NOT NULL DEFAULT 0 -- ya se ha mirado si hay portada y letra
);
CREATE INDEX download_state ON download(state, id);
