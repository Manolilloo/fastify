-- Al añadir una carpeta se busca cada archivo entre las canciones que ya hay: sin esto se recorrían todas.
CREATE INDEX recording_key ON recording(key);
