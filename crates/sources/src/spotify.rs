//! Leer una lista pública de Spotify con su enlace. Ni cuenta, ni claves, ni audio: solo los nombres que enseña su
//! propio reproductor para insertar en páginas. Cada canción se busca después en el catálogo, como las de un archivo.

use crate::{
    http::{Http, Request, fetch},
    import::{Disc, Entry, ParsedList},
};
use mp_core::{ErrorKind, SourceError, matching::Wanted};
use serde_json::Value;

/// Lo más que enseña de una lista. Si llega justo hasta aquí, puede que falten.
pub const SHOWN: usize = 100;

fn bad(m: &str) -> SourceError {
    SourceError::new(ErrorKind::Fatal, m)
}

pub fn is_link(s: &str) -> bool {
    let s = s.trim();
    s.starts_with("spotify:") || s.contains("spotify.com/") || s.contains("spotify.link/")
}

/// `playlist/…` o `album/…`, venga con idioma, con `?si=` o como `spotify:playlist:…`.
fn target(link: &str) -> Result<String, SourceError> {
    let link = link.trim();
    let mut parts = link.split(['/', ':', '?', '#']).skip_while(|p| !matches!(*p, "playlist" | "album" | "track" | "artist"));
    let (kind, id) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
    match kind {
        "playlist" | "album" if id.len() == 22 && id.chars().all(|c| c.is_ascii_alphanumeric()) => Ok(format!("{kind}/{id}")),
        "track" => Err(bad("ese enlace es de una canción, no de una lista. Búscala por su nombre")),
        "artist" => Err(bad("ese enlace es de un artista, no de una lista. Búscalo por su nombre")),
        _ if link.contains("spotify.link/") => {
            Err(bad("ese enlace es de los cortos. Ábrelo y copia el que sale en el navegador"))
        }
        _ => Err(bad("ese enlace de Spotify no es de una lista ni de un álbum")),
    }
}

pub fn read(http: &dyn Http, link: &str) -> Result<ParsedList, SourceError> {
    let url = format!("https://open.spotify.com/embed/{}", target(link)?);
    let ask = |lang: &str| parse(&get(http, &url, lang)?);
    // En inglés, como el catálogo de YouTube Music.
    let mut l = ask("en")?;
    // En cada idioma escribe distintos los artistas de allí. Con su nombre original se reconocen a la primera.
    let others: Vec<ParsedList> = std::thread::scope(|s| {
        let all = NAMES.map(|lang| s.spawn(move || ask(lang)));
        all.into_iter().filter_map(|t| t.join().ok()?.ok()).collect()
    });
    for o in others {
        for (e, x) in l.entries.iter_mut().zip(o.entries).filter(|(e, x)| e.spotify == x.spotify) {
            for a in x.wanted.artists {
                if !e.wanted.artists.contains(&a) && !e.wanted.aliases.contains(&a) {
                    e.wanted.aliases.push(a);
                }
            }
        }
    }
    Ok(l)
}

/// En qué disco está una canción, según su página. `None` si no lo dice.
pub fn disc(http: &dyn Http, track: &str) -> Option<Disc> {
    if track.len() != 22 || !track.chars().all(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    let page = get(http, &format!("https://open.spotify.com/track/{track}"), "en").ok()?;
    let meta = |name: &str| {
        let rest = page.split_once(&format!("=\"{name}\" content=\""))?.1;
        Some(plain(rest.split_once('"')?.0))
    };
    // «Artista · Disco · Song · 2018», y el nombre del disco también puede llevar puntos.
    let line = meta("og:description")?;
    let parts: Vec<&str> = line.split(" · ").collect();
    let name = parts.get(1..parts.len().checked_sub(2)?)?.join(" · ");
    (!name.is_empty()).then(|| Disc { name, track: meta("music:album:track").and_then(|n| n.parse().ok()) })
}

const NAMES: [&str; 4] = ["ja", "ko", "ru", "zh-TW"];

fn get(http: &dyn Http, url: &str, lang: &str) -> Result<String, SourceError> {
    let page = fetch(http, &Request::get(url).header("User-Agent", "Mozilla/5.0").header("Accept-Language", lang))?;
    Ok(String::from_utf8_lossy(&page).into_owned())
}
fn plain(s: &str) -> String {
    let s = s.replace("&quot;", "\"").replace("&#x27;", "'").replace("&#39;", "'").replace("&lt;", "<").replace("&gt;", ">");
    s.replace("&amp;", "&")
}

fn parse(page: &str) -> Result<ParsedList, SourceError> {
    let json = page.split_once("id=\"__NEXT_DATA__\"").and_then(|x| x.1.split_once('>')?.1.split_once("</script>")).map(|x| x.0);
    let changed = || SourceError::new(ErrorKind::Outdated, "Spotify ha cambiado su página: trae la lista con un archivo");
    let v: Value = serde_json::from_str(json.ok_or_else(changed)?).map_err(|_| changed())?;
    let list = &v["props"]["pageProps"]["state"]["data"]["entity"];
    let Some(tracks) = list["trackList"].as_array() else {
        // Cuando no la quiere enseñar contesta con un aviso en vez de con la lista.
        return Err(if v["props"]["pageProps"]["status"].is_number() {
            bad("Spotify no enseña esa lista. Mira que exista y que sea pública")
        } else {
            changed()
        });
    };
    let name = list["name"].as_str().filter(|n| !n.trim().is_empty()).unwrap_or("Lista de Spotify");
    let mut l = ParsedList { name: name.trim().into(), ..Default::default() };
    let album = (list["type"] == "album").then(|| l.name.clone());
    for t in tracks {
        let title = t["title"].as_str().unwrap_or_default().trim();
        // Los pódcast de una lista no son canciones.
        if title.is_empty() || t["entityType"].as_str().is_some_and(|e| e != "track") {
            l.skipped += 1;
            continue;
        }
        // Entre artistas pone un espacio de los que no se parten; el de «Tyler, The Creator» es normal.
        let artists = t["subtitle"].as_str().unwrap_or_default().split(",\u{a0}");
        let artists = artists.map(|a| a.replace('\u{a0}', " ").trim().to_string()).filter(|a| !a.is_empty()).collect();
        let duration_ms = t["duration"].as_u64().and_then(|d| u32::try_from(d).ok()).filter(|d| *d > 0);
        let wanted = Wanted { title: title.into(), artists, album: album.clone(), duration_ms, ..Default::default() };
        let spotify = t["uri"].as_str().and_then(|u| u.strip_prefix("spotify:track:")).map(Into::into);
        l.entries.push(Entry { wanted, direct: None, spotify });
    }
    if l.entries.is_empty() { Err(bad("esa lista de Spotify está vacía")) } else { Ok(l) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::{Fake, FakeHttp};

    const ID: &str = "37i9dQZF1DXcBWIGoYBM5M";

    #[test]
    fn links() {
        for l in [
            format!("https://open.spotify.com/playlist/{ID}?si=abc"),
            format!(" https://open.spotify.com/intl-es/playlist/{ID} "),
            format!("spotify:playlist:{ID}"),
        ] {
            assert!(is_link(&l));
            assert_eq!(target(&l).unwrap(), format!("playlist/{ID}"));
        }
        assert_eq!(target(&format!("https://open.spotify.com/album/{ID}")).unwrap(), format!("album/{ID}"));
        for l in
            [&format!("https://open.spotify.com/track/{ID}"), "https://open.spotify.com/playlist/../x", "https://spotify.link/a"]
        {
            assert!(is_link(l) && target(l).is_err(), "{l}");
        }
        assert!(!is_link("https://music.youtube.com/playlist?list=PL1"));
    }

    #[test]
    fn reads_names_and_says_why_not() {
        let page =
            |v: Value| format!("<html><script id=\"__NEXT_DATA__\" type=\"application/json\">{v}</script></html>").into_bytes();
        let list = serde_json::json!({"type": "playlist", "name": "La mía", "trackList": [
            {"title": "Una", "subtitle": "Tyler, The Creator,\u{a0}Dos y Medio", "duration": 200_500, "entityType": "track"},
            {"title": "Un pódcast", "subtitle": "X", "duration": 1, "entityType": "episode"},
        ]});
        let http = FakeHttp::default().on(
            "/embed/playlist/",
            Fake::Reply(200, page(serde_json::json!({"props": {"pageProps": {"state": {"data": {"entity": list}}}}}))),
        );
        let link = format!("https://open.spotify.com/playlist/{ID}");
        let l = read(&http, &link).unwrap();
        assert_eq!((l.name.as_str(), l.entries.len(), l.skipped), ("La mía", 1, 1));
        let w = &l.entries[0].wanted;
        assert_eq!((w.artists.join("|").as_str(), w.duration_ms), ("Tyler, The Creator|Dos y Medio", Some(200_500)));
        http.set("/embed/playlist/", Fake::Reply(200, page(serde_json::json!({"props": {"pageProps": {"status": 500}}}))));
        assert!(read(&http, &link).unwrap_err().message.contains("pública"));
        http.set("/embed/playlist/", Fake::Reply(200, b"<html></html>".to_vec()));
        assert_eq!(read(&http, &link).unwrap_err().kind, ErrorKind::Outdated);
        let page = r#"<meta property="og:description" content="Yuki Hayashi · Heroes &amp; Co · Parte 2 · Song · 2018"/><meta name="music:album:track" content="21"/>"#;
        http.set("/track/", Fake::Reply(200, page.into()));
        assert_eq!(disc(&http, ID), Some(Disc { name: "Heroes & Co · Parte 2".into(), track: Some(21) }));
        http.set("/track/", Fake::Reply(200, b"<html></html>".to_vec()));
        assert_eq!(disc(&http, ID), None);
    }
}
