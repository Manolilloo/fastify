//! Catálogo de YouTube Music por su API web interna, sin cuenta ni claves.
//! No es una API pública: todo lo que se lee aquí puede cambiar sin aviso, así que nada se da por supuesto.

use crate::{
    AlbumHit, AlbumPage, ArtistHit, ArtistPage, Catalog, Names, PlaylistHit, PlaylistPage, SearchKind, SearchResults, TimedLine,
    gate::{Gate, Pace},
    http::{Http, Request, check_status},
};
use mp_core::{AlbumRef, ArtistRef, ErrorKind, SourceError, SourceRef, Track};
use serde_json::{Value, json};
use std::sync::Arc;

const BASE: &str = "https://music.youtube.com/youtubei/v1/";
/// Páginas de 100 como mucho al leer una lista: 5000 canciones.
const MAX_PAGES: usize = 50;

#[derive(Clone)]
pub struct YouTube {
    http: Arc<dyn Http>,
    gate: Arc<Gate>,
    pace: Pace,
}

impl YouTube {
    pub fn new(http: Arc<dyn Http>, gate: Arc<Gate>) -> Self {
        Self { http, gate, pace: Pace::Interactive }
    }

    /// El mismo catálogo a ritmo lento, para importar listas largas.
    pub fn background(&self) -> Self {
        Self { pace: Pace::Background, ..self.clone() }
    }

    /// El mismo catálogo para traer una lista entera.
    pub fn batch(&self) -> Self {
        Self { pace: Pace::Batch, ..self.clone() }
    }

    fn call(&self, endpoint: &str, body: Value) -> Result<Value, SourceError> {
        // En inglés las etiquetas («Song», «Album») son estables. Los artistas y algún título sí se traducen: `names`.
        self.call_in("en", endpoint, body)
    }

    fn call_in(&self, lang: &str, endpoint: &str, body: Value) -> Result<Value, SourceError> {
        self.call_as(
            json!({"clientName": "WEB_REMIX", "clientVersion": "1.20261215.01.00", "hl": lang, "gl": "ES"}),
            endpoint,
            body,
        )
    }

    fn call_as(&self, client: Value, endpoint: &str, mut body: Value) -> Result<Value, SourceError> {
        body["context"] = json!({ "client": client });
        let req = Request::post(format!("{BASE}{endpoint}?prettyPrint=false"), body.to_string().into_bytes())
            .header("Content-Type", "application/json")
            .header("Origin", "https://music.youtube.com")
            .header("User-Agent", "Mozilla/5.0");
        self.gate.enter(self.pace)?;
        let r = self.send(&req);
        self.gate.report(&r);
        let v = r?;
        serde_json::from_slice(&v).map_err(|e| changed(format!("respuesta ilegible: {e}")))
    }
}

impl YouTube {
    fn send(&self, req: &Request) -> Result<Vec<u8>, SourceError> {
        let resp = self.http.open(req)?;
        if resp.status == 403 {
            // La página «Sorry…» de Google: demasiadas peticiones desde esta conexión.
            return Err(SourceError::new(ErrorKind::RateLimited, "YouTube ha bloqueado las búsquedas por un rato"));
        }
        check_status(resp.status)?;
        resp.bytes()
    }
}

/// YouTube ha cambiado algo: no sirve de nada reintentar.
fn changed(m: impl Into<String>) -> SourceError {
    SourceError::new(ErrorKind::Outdated, m)
}

impl Catalog for YouTube {
    fn search(&self, query: &str, kind: SearchKind) -> Result<SearchResults, SourceError> {
        let q = query.trim();
        if q.is_empty() {
            return Ok(SearchResults::default());
        }
        let code = match kind {
            SearchKind::Songs => "II",
            SearchKind::Videos => "IQ",
            SearchKind::Albums => "IY",
            SearchKind::Artists => "Ig",
            SearchKind::Playlists => "Io",
        };
        let d = self.call("search", json!({"query": q, "params": format!("EgWKAQ{code}AWoKEAkQBRAKEAMQBA==")}))?;
        if d.get("contents").is_none() {
            return Err(changed("la búsqueda no trae contenido"));
        }
        let mut items = Vec::new();
        walk(&d["contents"], "musicResponsiveListItemRenderer", &mut items);
        let mut out = SearchResults::default();
        for i in items {
            match kind {
                SearchKind::Songs | SearchKind::Videos => out.tracks.extend(track(i, None)),
                SearchKind::Albums => out.albums.extend(album_row(i)),
                SearchKind::Artists => out.artists.extend(artist_row(i)),
                SearchKind::Playlists => out.playlists.extend(playlist_row(i)),
            }
        }
        Ok(out)
    }

    fn album(&self, id: &str) -> Result<AlbumPage, SourceError> {
        let d = self.call("browse", json!({"browseId": id}))?;
        let h = first(&d, "musicResponsiveHeaderRenderer").ok_or_else(|| changed("álbum sin cabecera"))?;
        let subtitle: Vec<&str> = texts(&h["subtitle"]).collect();
        let artists = artist_runs(&h["straplineTextOne"]);
        let album = AlbumHit {
            id: id.into(),
            title: joined(&h["title"]),
            artist: joined(&h["straplineTextOne"]),
            kind: subtitle.first().copied().unwrap_or_default().into(),
            year: subtitle.iter().find(|s| is_year(s)).map(|s| s.to_string()),
            cover: cover(&h["thumbnail"]),
        };
        let ctx =
            Context { album: AlbumRef { name: album.title.clone(), id: Some(id.into()) }, artists, cover: album.cover.clone() };
        let mut items = Vec::new();
        if let Some(shelf) = first(&d, "musicShelfRenderer") {
            walk(&shelf["contents"], "musicResponsiveListItemRenderer", &mut items);
        }
        let mut tracks: Vec<Track> = items.into_iter().filter_map(|i| track(i, Some(&ctx))).collect();
        // La página enseña el videoclip si lo hay, con otro montaje; la lista interna del álbum trae la canción.
        // Si no se puede leer, mejor el álbum así que ninguno.
        if tracks.iter().any(|t| t.video)
            && let Some(list) = album_list(&d)
            && let Ok(songs) = self.call("browse", json!({"browseId": format!("VL{list}")})).and_then(|d| self.shelf(d))
        {
            for t in tracks.iter_mut().filter(|t| t.video) {
                let same = |x: &&Track| !x.video && x.title == t.title && x.duration_ms == t.duration_ms;
                if let Some(x) = songs.0.iter().find(same) {
                    (t.source, t.video) = (x.source.clone(), false);
                }
            }
        }
        Ok(AlbumPage { tracks, album })
    }

    fn artist(&self, id: &str) -> Result<ArtistPage, SourceError> {
        let d = self.call("browse", json!({"browseId": id}))?;
        let h = first(&d, "musicImmersiveHeaderRenderer")
            .or_else(|| first(&d, "musicVisualHeaderRenderer"))
            .or_else(|| first(&d, "musicHeaderRenderer"))
            .ok_or_else(|| changed("artista sin cabecera"))?;
        let artist = ArtistHit { id: id.into(), name: joined(&h["title"]), cover: cover(h) };
        let mut page = ArtistPage {
            listeners: texts(&h["monthlyListenerCount"]).next().and_then(|t| t.split_whitespace().next()).map(Into::into),
            about: Some(joined(&h["description"])).filter(|t| !t.is_empty()),
            artist,
            ..Default::default()
        };
        if let Some(shelf) = first(&d, "musicShelfRenderer") {
            let mut items = Vec::new();
            walk(&shelf["contents"], "musicResponsiveListItemRenderer", &mut items);
            page.top = items.into_iter().filter_map(|i| track(i, None)).collect();
            page.all_songs =
                shelf["bottomEndpoint"]["browseEndpoint"]["browseId"].as_str().map(|s| s.trim_start_matches("VL").into());
        }
        let mut shelves = Vec::new();
        walk(&d, "musicCarouselShelfRenderer", &mut shelves);
        for s in shelves {
            let title = joined(&s["header"]["musicCarouselShelfBasicHeaderRenderer"]["title"]);
            let hits = cards_of(s).into_iter().filter_map(|c| album_card(c, &page.artist.name));
            match title.as_str() {
                "Albums" => page.albums.extend(hits),
                "Singles" | "Singles & EPs" => page.singles.extend(hits),
                "Videos" => page.videos.extend(cards_of(s).into_iter().filter_map(video_card)),
                _ => {}
            }
        }
        Ok(page)
    }

    fn playlist(&self, id: &str) -> Result<PlaylistPage, SourceError> {
        let id = id.trim_start_matches("VL");
        let d = self.call("browse", json!({"browseId": format!("VL{id}")}))?;
        let h = first(&d, "musicResponsiveHeaderRenderer")
            .ok_or_else(|| SourceError::new(ErrorKind::Unavailable, "la lista no existe, es privada o está vacía"))?;
        let (title, cover) = (joined(&h["title"]), cover(&h["thumbnail"]));
        let (tracks, unavailable) = self.shelf(d)?;
        Ok(PlaylistPage { id: id.into(), title, tracks, unavailable, cover })
    }

    fn related(&self, id: &str) -> Result<Vec<Track>, SourceError> {
        // La radio de la canción: la misma que sale al darle a «Iniciar mix».
        let d = self.call("next", json!({"videoId": id, "playlistId": format!("RDAMVM{id}")}))?;
        let mut rows = Vec::new();
        walk(&d, "playlistPanelVideoRenderer", &mut rows);
        if rows.is_empty() {
            return Err(SourceError::new(ErrorKind::Unavailable, "esa canción no tiene relacionadas"));
        }
        Ok(rows.into_iter().filter_map(panel_row).filter(|t| t.source.id != id).collect())
    }

    fn popular(&self) -> Result<Vec<Track>, SourceError> {
        let d = self.call("browse", json!({"browseId": "FEmusic_charts"}))?;
        let mut cards = Vec::new();
        walk(&d, "musicTwoRowItemRenderer", &mut cards);
        let list = cards
            .into_iter()
            .find_map(|c| c["navigationEndpoint"]["browseEndpoint"]["browseId"].as_str().filter(|b| b.starts_with("VL")))
            .ok_or_else(|| changed("las listas de éxitos no traen ninguna"))?;
        Ok(self.playlist(list)?.tracks)
    }

    fn lyrics(&self, id: &str) -> Result<Option<Vec<TimedLine>>, SourceError> {
        let d = self.call("next", json!({"videoId": id}))?;
        let mut tabs = Vec::new();
        walk(&d, "browseId", &mut tabs);
        let Some(page) = tabs.into_iter().filter_map(Value::as_str).find(|b| b.starts_with("MPLY")) else { return Ok(None) };
        // La web solo da el texto; los tiempos se los da a la aplicación del móvil.
        let client = json!({"clientName": "ANDROID_MUSIC", "clientVersion": "7.21.50", "hl": "en", "gl": "ES"});
        let d = self.call_as(client, "browse", json!({"browseId": page}))?;
        let ms = |v: &Value| v.as_str().and_then(|s| s.parse().ok()).or_else(|| v.as_u64().and_then(|n| u32::try_from(n).ok()));
        let line = |l: &Value| {
            let c = &l["cueRange"];
            let text = l["lyricLine"].as_str()?.trim_matches(|c: char| c == '♪' || c.is_whitespace()).to_string();
            Some(TimedLine {
                start_ms: ms(&c["startTimeMilliseconds"])?,
                end_ms: ms(&c["endTimeMilliseconds"]).unwrap_or(0),
                text,
            })
        };
        let lines: Vec<TimedLine> =
            first(&d, "timedLyricsData").and_then(Value::as_array).into_iter().flatten().filter_map(line).collect();
        Ok(Some(lines).filter(|l| l.iter().any(|l| !l.text.is_empty())))
    }

    fn names(&self, id: &str, lang: &str) -> Result<Option<Names>, SourceError> {
        let d = self.call_in(lang, "next", json!({"videoId": id}))?;
        let mut rows = Vec::new();
        walk(&d, "playlistPanelVideoRenderer", &mut rows);
        Ok(rows.into_iter().find(|r| r["videoId"].as_str() == Some(id)).map(|r| {
            // «Artista, Otro • Disco • 2025»: los nombres están antes del primer punto y no siempre enlazan.
            let line = joined(&r["longBylineText"]);
            let mut artists: Vec<String> = artist_runs(&r["longBylineText"]).into_iter().map(|a| a.name).collect();
            if artists.is_empty() {
                artists.extend(line.split(" • ").next().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()));
            }
            Names { title: joined(&r["title"]), artists }
        }))
    }
}

impl YouTube {
    /// Las canciones de una lista, todas las páginas, y cuántas ya no están.
    fn shelf(&self, mut d: Value) -> Result<(Vec<Track>, usize), SourceError> {
        let (mut tracks, mut unavailable) = (Vec::new(), 0);
        // Solo la estantería de la lista: debajo puede haber sugerencias que no son suyas.
        let mut scope = first(&d, "musicPlaylistShelfRenderer").cloned().unwrap_or(Value::Null);
        for _ in 0..MAX_PAGES {
            let mut items = Vec::new();
            walk(&scope, "musicResponsiveListItemRenderer", &mut items);
            for i in items {
                match track(i, None) {
                    Some(t) => tracks.push(t),
                    None => unavailable += 1,
                }
            }
            let Some(token) = continuation(&scope) else { break };
            d = self.call("browse", json!({"continuation": token}))?;
            scope = first(&d, "continuationItems").cloned().unwrap_or(Value::Null);
        }
        Ok((tracks, unavailable))
    }
}

/// Saca el identificador de lista de un enlace de YouTube o YouTube Music.
pub fn playlist_id(s: &str) -> Option<String> {
    let s = s.trim();
    let id = match s.split_once("list=") {
        Some((_, r)) => r.split(['&', '#']).next().unwrap_or_default(),
        None if !s.contains(['/', ' ']) && ["PL", "OL", "RD", "UU", "FL", "VL"].iter().any(|p| s.starts_with(p)) => s,
        None => return None,
    };
    let ok = id.len() > 10 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    ok.then(|| id.trim_start_matches("VL").to_string())
}

// ---- lectura del JSON ----

fn walk<'a>(v: &'a Value, key: &str, out: &mut Vec<&'a Value>) {
    match v {
        Value::Object(m) => {
            for (k, x) in m {
                if k == key {
                    out.push(x);
                } else {
                    walk(x, key, out);
                }
            }
        }
        Value::Array(a) => a.iter().for_each(|x| walk(x, key, out)),
        _ => {}
    }
}

fn first<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    match v {
        Value::Object(m) => m.get(key).or_else(|| m.values().find_map(|x| first(x, key))),
        Value::Array(a) => a.iter().find_map(|x| first(x, key)),
        _ => None,
    }
}

fn runs(v: &Value) -> impl Iterator<Item = &Value> {
    v["runs"].as_array().into_iter().flatten()
}
fn texts(v: &Value) -> impl Iterator<Item = &str> {
    runs(v).filter_map(|r| r["text"].as_str())
}
fn joined(v: &Value) -> String {
    texts(v).collect::<String>().trim().to_string()
}
fn is_year(s: &str) -> bool {
    s.len() == 4 && s.bytes().all(|b| b.is_ascii_digit())
}
fn browse(r: &Value) -> Option<(&str, &str)> {
    let b = &r["navigationEndpoint"]["browseEndpoint"];
    let page = b["browseEndpointContextSupportedConfigs"]["browseEndpointContextMusicConfig"]["pageType"].as_str()?;
    Some((b["browseId"].as_str()?, page))
}

/// «3:34» o «1:02:03» en milisegundos.
pub fn parse_clock(s: &str) -> Option<u32> {
    let parts: Vec<&str> = s.trim().split(':').collect();
    if !(2..=3).contains(&parts.len())
        || parts.iter().any(|p| p.is_empty() || p.len() > 2 || !p.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    Some(parts.iter().fold(0u32, |a, p| a * 60 + p.parse::<u32>().unwrap_or(0)) * 1000)
}

/// Portada más grande; si es de disco, a 544 px.
fn cover(v: &Value) -> Option<String> {
    let t = first(v, "thumbnails")?.as_array()?;
    let url = t.last()?["url"].as_str()?;
    if url.contains("googleusercontent.com") || url.contains("ggpht.com") {
        return Some(format!("{}=w544-h544-l90-rj", url.split('=').next()?));
    }
    Some(url.to_string())
}

fn artist_runs(v: &Value) -> Vec<ArtistRef> {
    runs(v)
        .filter_map(|r| {
            let (id, page) = browse(r)?;
            (page.ends_with("_ARTIST") || page.ends_with("_USER_CHANNEL"))
                .then(|| ArtistRef { name: r["text"].as_str().unwrap_or_default().trim().into(), id: Some(id.into()) })
        })
        .collect()
}

struct Context {
    album: AlbumRef,
    artists: Vec<ArtistRef>,
    cover: Option<String>,
}

const KINDS: &[&str] = &["Song", "Video", "Album", "Single", "EP", "Artist", "Playlist", "Episode", "Podcast", "Profile"];

fn is_count(s: &str) -> bool {
    [" plays", " play", " views", " view", " likes", " monthly audience", " subscribers"].iter().any(|e| s.ends_with(e))
}

fn columns(i: &Value) -> impl Iterator<Item = &Value> {
    i["flexColumns"].as_array().into_iter().flatten().map(|c| &c["musicResponsiveListItemFlexColumnRenderer"]["text"])
}

fn track(i: &Value, ctx: Option<&Context>) -> Option<Track> {
    if i["musicItemRendererDisplayPolicy"].as_str().is_some_and(|p| p.contains("GREY_OUT")) {
        return None;
    }
    let mut cols = columns(i);
    let title_col = cols.next()?;
    let watch = runs(title_col).find_map(|r| r["navigationEndpoint"]["watchEndpoint"].as_object());
    let id = i["playlistItemData"]["videoId"].as_str().or_else(|| watch.and_then(|w| w.get("videoId")?.as_str()))?;
    let title = joined(title_col);
    if title.is_empty() {
        return None;
    }
    let kind = watch
        .and_then(|w| w.get("watchEndpointMusicSupportedConfigs")?["watchEndpointMusicConfig"]["musicVideoType"].as_str())
        .unwrap_or_default();

    let (mut artists, mut album, mut duration, mut plain) = (Vec::new(), None, None, Vec::new());
    for c in cols {
        artists.extend(artist_runs(c));
        for r in runs(c) {
            let text = r["text"].as_str().unwrap_or_default().trim();
            match browse(r) {
                Some((id, page)) if page.ends_with("_ALBUM") => album = Some(AlbumRef { name: text.into(), id: Some(id.into()) }),
                Some(_) => {}
                None if duration.is_none() && parse_clock(text).is_some() => duration = parse_clock(text),
                None if text.is_empty() || ["•", "&", ","].contains(&text) || KINDS.contains(&text) || is_count(text) => {}
                None => plain.push(text.to_string()),
            }
        }
    }
    for c in i["fixedColumns"].as_array().into_iter().flatten() {
        duration = duration.or_else(|| parse_clock(&joined(&c["musicResponsiveListItemFixedColumnRenderer"]["text"])));
    }
    if artists.is_empty() {
        // Colaboraciones y artistas sin página llegan como texto suelto, en primer lugar.
        artists = match ctx {
            Some(c) if plain.is_empty() => c.artists.clone(),
            _ => plain.into_iter().take(1).map(|name| ArtistRef { name, id: None }).collect(),
        };
    }
    Some(Track {
        title,
        artists,
        album: album.or_else(|| ctx.map(|c| c.album.clone())),
        duration_ms: duration,
        isrc: None,
        cover: cover(&i["thumbnail"]).or_else(|| ctx.and_then(|c| c.cover.clone())),
        source: SourceRef::youtube(id),
        video: !kind.is_empty() && !kind.ends_with("_ATV"),
    })
}

/// Lista interna de un álbum: la que suena al darle a reproducir.
/// Fila de una cola de YouTube Music: «Artista, Otro • Disco • 2025».
fn panel_row(r: &Value) -> Option<Track> {
    let line = &r["longBylineText"];
    let mut artists = artist_runs(line);
    if artists.is_empty() {
        let name = joined(line).split(" • ").next()?.trim().to_string();
        artists.extend((!name.is_empty()).then_some(ArtistRef { name, id: None }));
    }
    let album = runs(line).find_map(|x| match browse(x) {
        Some((id, page)) if page.ends_with("_ALBUM") => {
            Some(AlbumRef { name: x["text"].as_str()?.trim().into(), id: Some(id.into()) })
        }
        _ => None,
    });
    let kind = &r["navigationEndpoint"]["watchEndpoint"]["watchEndpointMusicSupportedConfigs"]["watchEndpointMusicConfig"];
    let kind = kind["musicVideoType"].as_str().unwrap_or_default();
    let title = joined(&r["title"]);
    if title.is_empty() || artists.is_empty() {
        return None;
    }
    Some(Track {
        title,
        artists,
        album,
        duration_ms: parse_clock(&joined(&r["lengthText"])),
        isrc: None,
        cover: cover(&r["thumbnail"]),
        source: SourceRef::youtube(r["videoId"].as_str()?),
        video: !kind.ends_with("_ATV"),
    })
}

fn album_list(d: &Value) -> Option<&str> {
    let mut v = Vec::new();
    walk(d, "watchEndpoint", &mut v);
    v.into_iter().filter_map(|w| w["playlistId"].as_str()).find(|p| p.starts_with("OLAK"))
}

fn row_id<'a>(i: &'a Value, prefix: &[&str]) -> Option<&'a str> {
    let id = i["navigationEndpoint"]["browseEndpoint"]["browseId"].as_str()?;
    prefix.iter().any(|p| id.starts_with(p)).then_some(id)
}

fn album_row(i: &Value) -> Option<AlbumHit> {
    let id = row_id(i, &["MPRE"])?;
    let mut cols = columns(i);
    let title = joined(cols.next()?);
    let parts: Vec<String> =
        cols.next().map(|c| joined(c)).unwrap_or_default().split(" • ").map(|s| s.trim().to_string()).collect();
    Some(album_from(id, title, &parts, cover(&i["thumbnail"]), ""))
}

fn album_card(c: &Value, artist: &str) -> Option<AlbumHit> {
    let id = row_id(c, &["MPRE"])?;
    let parts: Vec<String> = joined(&c["subtitle"]).split(" • ").map(|s| s.trim().to_string()).collect();
    Some(album_from(id, joined(&c["title"]), &parts, cover(&c["thumbnailRenderer"]), artist))
}

fn cards_of(shelf: &Value) -> Vec<&Value> {
    let mut cards = Vec::new();
    walk(&shelf["contents"], "musicTwoRowItemRenderer", &mut cards);
    cards
}

/// Un videoclip de la página de un artista. No dice cuánto dura.
fn video_card(c: &Value) -> Option<Track> {
    let title = joined(&c["title"]);
    let artists = artist_runs(&c["subtitle"]);
    if title.is_empty() || artists.is_empty() {
        return None;
    }
    Some(Track {
        title,
        artists,
        album: None,
        duration_ms: None,
        isrc: None,
        cover: cover(&c["thumbnailRenderer"]),
        source: SourceRef::youtube(c["navigationEndpoint"]["watchEndpoint"]["videoId"].as_str()?),
        video: true,
    })
}

fn album_from(id: &str, title: String, parts: &[String], cover: Option<String>, artist: &str) -> AlbumHit {
    let kind = parts.iter().find(|p| ["Album", "Single", "EP"].contains(&p.as_str())).cloned().unwrap_or_default();
    let year = parts.iter().find(|p| is_year(p)).cloned();
    let who = parts.iter().find(|p| **p != kind && Some(*p) != year.as_ref() && !is_count(p)).cloned();
    AlbumHit { id: id.into(), title, artist: who.unwrap_or_else(|| artist.into()), kind, year, cover }
}

fn artist_row(i: &Value) -> Option<ArtistHit> {
    let id = row_id(i, &["UC", "MPLA"])?;
    Some(ArtistHit { id: id.into(), name: joined(columns(i).next()?), cover: cover(&i["thumbnail"]) })
}

fn playlist_row(i: &Value) -> Option<PlaylistHit> {
    let id = row_id(i, &["VL"])?.trim_start_matches("VL");
    let mut cols = columns(i);
    let title = joined(cols.next()?);
    // «Autor • 2.8M views»; a veces delante va «Playlist».
    let line: Vec<&str> = cols.next().map(|c| texts(c).filter(|t| t.trim() != "•").collect()).unwrap_or_default();
    let views = line.iter().find_map(|t| t.strip_suffix(" views")).map(Into::into);
    let author = line.iter().find(|t| **t != "Playlist" && !t.ends_with(" views") && !t.ends_with(" songs"));
    let author = author.map(|a| a.trim().to_string()).unwrap_or_default();
    (!title.is_empty()).then(|| PlaylistHit { id: id.into(), title, author, views, cover: cover(&i["thumbnail"]) })
}

/// Marca para pedir la página siguiente. Va en el último elemento de la lista.
fn continuation(scope: &Value) -> Option<&str> {
    let item = first(scope, "continuationItemRenderer")?;
    first(item, "continuationCommand")?["token"].as_str()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clocks() {
        assert_eq!(parse_clock("3:34"), Some(214_000));
        assert_eq!(parse_clock("1:02:03"), Some(3_723_000));
        assert_eq!(parse_clock("2019"), None);
        assert_eq!(parse_clock("1.1B plays"), None);
        assert_eq!(parse_clock("a:bc"), None);
    }

    #[test]
    fn playlist_links() {
        let id = "PLFgquLnL59alCl_2TQvOiD5Vgm1hCaGSI";
        for s in [
            format!("https://music.youtube.com/playlist?list={id}&si=abc"),
            format!("https://www.youtube.com/watch?v=xx&list={id}&index=2"),
            id.to_string(),
            format!("VL{id}"),
        ] {
            assert_eq!(playlist_id(&s).as_deref(), Some(id), "{s}");
        }
        assert_eq!(playlist_id("https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M"), None);
        assert_eq!(playlist_id("PLAYLIST DE VERANO"), None);
        assert_eq!(playlist_id("https://x/?list=../../etc"), None);
    }
}
