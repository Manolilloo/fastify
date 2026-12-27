-- Respuestas de YouTube Music ya leídas (álbumes, artistas, listas, parecidas): se enseñan al instante, también sin red.
CREATE TABLE page (key TEXT PRIMARY KEY, at INTEGER NOT NULL, data TEXT NOT NULL) WITHOUT ROWID;
