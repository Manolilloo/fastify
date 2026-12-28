//! Los grupos del Inicio: mezclas, artistas, discos y canciones, cada uno con su motivo.

use crate::{
    home::{Because, Suggestion},
    radio::{Mix, of_song, of_track},
};
use mp_core::{SourceRef, Track, text::fold};
use mp_library::{Library, Song, home::track_key};
use mp_sources::{AlbumHit, ArtistHit, ArtistPage};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

const MIX: usize = 25;
/// Un grupo con menos que esto no llena ni una fila.
const LEAST: usize = 4;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MixCard {
    pub id: String,
    pub title: String,
    /// Quién sale en ella.
    pub subtitle: String,
    /// Cuatro portadas distintas como mucho; la primera es la de la canción de la que parte.
    pub covers: Vec<String>,
    pub tracks: Vec<Track>,
}

/// Una tarjeta. `type` dice cómo se pinta y qué se abre.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Card {
    /// De fuera: se abre con `song_page` y su ficha.
    Track {
        track: Track,
        color: Option<String>,
    },
    /// De su biblioteca.
    Song {
        song: Box<Song>,
    },
    Album {
        album: AlbumHit,
        color: Option<String>,
    },
    Artist {
        artist: ArtistHit,
        color: Option<String>,
    },
    Mix {
        mix: MixCard,
        color: Option<String>,
    },
}

impl Card {
    pub fn cover(&self) -> Option<&str> {
        match self {
            Self::Track { track, .. } => track.cover.as_deref(),
            Self::Song { song } => song.cover.as_deref(),
            Self::Album { album, .. } => album.cover.as_deref(),
            Self::Artist { artist, .. } => artist.cover.as_deref(),
            Self::Mix { mix, .. } => mix.covers.first().map(String::as_str),
        }
    }
    pub fn color(&self) -> Option<&str> {
        match self {
            Self::Song { song } => song.color.as_deref(),
            Self::Track { color, .. } | Self::Album { color, .. } | Self::Artist { color, .. } | Self::Mix { color, .. } => {
                color.as_deref()
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Mixes,
    /// Porque ha escuchado `because`.
    Because,
    /// Artistas nuevos que pegan con los suyos.
    Artists,
    /// Discos de los artistas que más pone.
    Albums,
    /// Canciones que no tiene de esos mismos artistas.
    FromArtists,
    /// Discos de los artistas nuevos.
    NewAlbums,
    /// Suyas que no suenan desde hace dos semanas o nunca, otras cada día.
    Again,
    Popular,
}

#[derive(Clone, Debug, Serialize)]
pub struct Group {
    pub kind: Kind,
    /// Listo para enseñar.
    pub title: String,
    pub because: Option<Because>,
    pub items: Vec<Card>,
}

/// Lo que se guarda entre una renovación y otra.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Stock {
    pub mixes: Vec<MixCard>,
    pub artists: Vec<ArtistHit>,
    pub albums: Vec<AlbumHit>,
    pub from_artists: Vec<Track>,
    pub new_albums: Vec<AlbumHit>,
    pub popular: Vec<Track>,
}

pub fn as_track(s: &Song) -> Option<Track> {
    Some(Track {
        title: s.title.clone(),
        artists: s.artists.clone(),
        album: s.album.clone(),
        duration_ms: s.duration_ms,
        isrc: s.isrc.clone(),
        cover: s.cover.clone(),
        // `remember` la reconoce por su fuente: no se duplica.
        source: s.sources.first().cloned().unwrap_or_else(|| SourceRef::youtube("")),
        video: s.video,
    })
    .filter(|t| !t.source.id.is_empty())
}

fn card(id: String, title: String, tracks: Vec<Track>) -> MixCard {
    let (mut covers, mut names) = (Vec::new(), Vec::new());
    for t in &tracks {
        if let Some(c) = t.cover.as_ref().filter(|c| covers.len() < 4 && !covers.contains(*c)) {
            covers.push(c.clone());
        }
        let name = of_track(t).1;
        if names.len() < 4 && !name.is_empty() && !names.contains(&name) {
            names.push(name);
        }
    }
    let subtitle = names.join(", ");
    MixCard { id, title, subtitle, covers, tracks }
}

/// Una mezcla por canción de partida y, delante, otra que junta lo suyo con lo nuevo.
pub fn mixes(from: &[(Song, Vec<Track>)], own: &[Song]) -> Vec<MixCard> {
    let mut out = Vec::new();
    for (s, related) in from {
        let (title, artist) = of_song(s);
        let mut m = Mix::default();
        m.queued(title, artist);
        let mut tracks: Vec<Track> = as_track(s).into_iter().collect();
        tracks.extend(m.choose(related.clone(), MIX - 1, of_track));
        if tracks.len() >= 10 {
            out.push(card(format!("song:{}", s.id), format!("Mezcla de {artist}"), tracks));
        }
    }
    let mine = Mix::default().choose(own.iter().filter_map(as_track).collect(), MIX / 2 + 1, of_track);
    if mine.len() >= LEAST && !out.is_empty() {
        let mut m = Mix::default();
        own.iter().map(of_song).for_each(|(t, a)| m.queued(t, a));
        // De cada mezcla, por turnos: así no manda ninguna.
        let longest = out.iter().map(|x| x.tracks.len()).max().unwrap_or(0);
        let new = (1..longest).flat_map(|i| out.iter().filter_map(move |x| x.tracks.get(i).cloned())).collect();
        let mut new = m.choose(new, mine.len(), of_track).into_iter();
        let tracks = mine.into_iter().flat_map(|t| [Some(t), new.next()]).flatten().collect();
        out.insert(0, card("own".into(), "Tu mezcla".into(), tracks));
    }
    out
}

/// Artistas que salen en las parecidas y no conoce: primero los que pegan con más canciones suyas.
pub fn new_artists<'a>(lists: impl Iterator<Item = &'a [Track]>, known: &HashSet<String>) -> Vec<String> {
    let mut score: HashMap<&str, (usize, usize)> = HashMap::new();
    let mut order = Vec::new();
    for l in lists {
        let mut here = HashSet::new();
        for a in l.iter().filter_map(|t| t.artists.first()) {
            let Some(id) = a.id.as_deref().filter(|i| i.starts_with("UC") && !known.contains(&fold(&a.name))) else { continue };
            let e = score.entry(id).or_insert_with(|| {
                order.push(id);
                (0, 0)
            });
            e.0 += usize::from(here.insert(id));
            e.1 += 1;
        }
    }
    order.sort_by_key(|i| std::cmp::Reverse(score[i]));
    order.into_iter().map(Into::into).collect()
}

/// Los discos de varios artistas, uno de cada por turnos.
pub fn albums(pages: &[ArtistPage], each: usize) -> Vec<AlbumHit> {
    let all: Vec<Vec<&AlbumHit>> = pages.iter().map(|p| p.albums.iter().chain(&p.singles).take(each).collect()).collect();
    let mut seen = HashSet::new();
    (0..each).flat_map(|i| all.iter().filter_map(move |a| a.get(i).copied())).filter(|a| seen.insert(&a.id)).cloned().collect()
}

/// Lo más escuchado de varios artistas que aún no tiene.
pub fn songs(pages: &[ArtistPage], known: &HashSet<String>) -> Vec<Track> {
    let longest = pages.iter().map(|p| p.top.len()).max().unwrap_or(0);
    let all = (0..longest).flat_map(|i| pages.iter().filter_map(move |p| p.top.get(i).cloned()));
    Mix::default().choose(all.filter(|t| !known.contains(&track_key(t))).collect(), 16, of_track)
}

/// El título sin lo que va entre paréntesis: en el nombre de una fila solo estorba.
fn short(title: &str) -> &str {
    match title.find(['(', '[']) {
        Some(i) if i > 0 => title[..i].trim_end(),
        _ => title,
    }
}

/// Dos versiones de la misma canción darían dos filas con el mismo nombre.
fn same_song(a: &Because, b: &Because) -> bool {
    short(&a.title).to_lowercase() == short(&b.title).to_lowercase() && a.artist.to_lowercase() == b.artist.to_lowercase()
}

/// Todo en orden, sin lo que ya ha escuchado o guardado desde que se preparó.
pub fn groups(lib: &Library, stock: Stock, suggestions: &[Suggestion], again: Vec<Song>) -> Vec<Group> {
    let color = |c: Option<&str>| c.and_then(|c| lib.color(c).ok().flatten());
    let track = |track: Track| Card::Track { color: color(track.cover.as_deref()), track };
    let album = |album: AlbumHit| Card::Album { color: color(album.cover.as_deref()), album };
    let fresh = |v: Vec<Track>| v.into_iter().filter(|t| !lib.knows_video(&t.source.id).unwrap_or(false));

    let mut why: Vec<(Because, Vec<Card>)> = Vec::new();
    for s in suggestions {
        let Some(b) = &s.because else { continue };
        let c = Card::Track { track: s.track.clone(), color: s.color.clone() };
        match why.iter_mut().find(|w| w.0.id == b.id || same_song(&w.0, b)) {
            Some(w) if w.0.id == b.id => w.1.push(c),
            // La misma canción guardada dos veces: con una fila basta.
            Some(_) => {}
            None => why.push((b.clone(), vec![c])),
        }
    }
    let mut why = why.into_iter().filter(|w| w.1.len() >= LEAST).map(|(b, items)| Group {
        kind: Kind::Because,
        title: format!("Porque te gusta {}", short(&b.title)),
        because: Some(b),
        items,
    });
    let mut out = Vec::new();
    let mut add = |kind, title: &str, items: Vec<Card>, least: usize| {
        if items.len() >= least {
            out.push(Group { kind, title: title.into(), because: None, items });
        }
        out.extend(why.next());
    };
    let mix = |mix: MixCard| Card::Mix { color: color(mix.covers.first().map(String::as_str)), mix };
    let artist = |artist: ArtistHit| Card::Artist { color: color(artist.cover.as_deref()), artist };
    add(Kind::Mixes, "Mezclas para ti", stock.mixes.into_iter().map(mix).collect(), 1);
    add(Kind::Artists, "Artistas por descubrir", stock.artists.into_iter().map(artist).collect(), LEAST);
    add(Kind::Again, "De tu biblioteca, para hoy", again.into_iter().map(|s| Card::Song { song: Box::new(s) }).collect(), LEAST);
    add(Kind::Albums, "Discos de tus artistas", stock.albums.into_iter().map(album).collect(), LEAST);
    add(Kind::FromArtists, "Más de tus artistas", fresh(stock.from_artists).map(track).collect(), LEAST);
    add(Kind::NewAlbums, "Discos por descubrir", stock.new_albums.into_iter().map(album).collect(), LEAST);
    add(Kind::Popular, "Lo más escuchado ahora", fresh(stock.popular).take(20).map(track).collect(), LEAST);
    out
}
