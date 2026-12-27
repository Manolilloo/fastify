-- Cómo se escribe un artista en su idioma. YouTube lo da en inglés, y las letras están con el original.
CREATE TABLE artist_alias (
  artist TEXT NOT NULL,             -- canal del artista o, si no tiene, su nombre
  name TEXT NOT NULL,
  PRIMARY KEY (artist, name)
) WITHOUT ROWID;
-- Lo que se dio por «sin letra» se buscó sin esos nombres: se vuelve a mirar.
DELETE FROM lyrics WHERE source='ninguna' AND chosen=0;
