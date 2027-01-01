-- Lo fuerte que suena cada archivo, para igualarlos. La clave es el identificador de YouTube o la ruta.
CREATE TABLE loudness (
  key TEXT PRIMARY KEY,
  lufs REAL NOT NULL,
  peak REAL NOT NULL
) WITHOUT ROWID;
