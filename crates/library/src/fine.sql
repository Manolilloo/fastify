-- Lo mismo que lyrics_heard, afinado además con la voz apartada de la música.
CREATE TABLE lyrics_fine (
  recording_id INTEGER PRIMARY KEY REFERENCES recording(id) ON DELETE CASCADE,
  key TEXT NOT NULL,
  data TEXT                         -- NULL: no mejora la que había
);
