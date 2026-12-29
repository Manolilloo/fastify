//! Lectura de respuestas reales de YouTube Music, grabadas el 27-12-2026 y recortadas.

use mp_core::ErrorKind;
use mp_sources::{
    Catalog, SearchKind,
    gate::Gate,
    http::{Fake, FakeHttp},
    youtube::YouTube,
};
use std::sync::{Arc, atomic::Ordering};

fn dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pruebas/youtube")
}
fn yt(h: FakeHttp) -> YouTube {
    YouTube::new(Arc::new(h), Arc::new(Gate::open()))
}

#[test]
fn songs() {
    let r = yt(FakeHttp::default().file("/search", dir().join("buscar-canciones.json")))
        .search("yoasobi アイドル", SearchKind::Songs)
        .unwrap();
    assert_eq!(r.tracks.len(), 20);
    let t = &r.tracks[0];
    assert_eq!(
        (t.title.as_str(), t.artist_line().as_str(), t.duration_ms, t.video),
        ("アイドル", "YOASOBI", Some(214_000), false)
    );
    assert_eq!(t.album.as_ref().unwrap().name, "アイドル");
    assert!(t.artists[0].id.as_deref().unwrap().starts_with("UC"));
    assert!(t.cover.as_deref().unwrap().starts_with("https://"));
    assert!(r.tracks.iter().all(|t| t.source.id.len() == 11 && !t.artists.is_empty() && t.duration_ms.is_some()));
    // Las reproducciones no se cuelan como artista.
    assert!(r.tracks.iter().flat_map(|t| &t.artists).all(|a| !a.name.contains("plays") && !a.name.contains('•')));
}

#[test]
fn public_playlists() {
    let r = yt(FakeHttp::default().file("/search", dir().join("buscar-listas.json")))
        .search("rock español", SearchKind::Playlists)
        .unwrap();
    assert_eq!((r.playlists.len(), r.tracks.len()), (4, 0));
    let p = &r.playlists[1];
    assert_eq!((p.title.as_str(), p.author.as_str()), ("Los 80 y 90: Éxitos Rock Español", "Warner Music Spain"));
    assert_eq!((p.id.as_str(), p.views.as_deref()), ("PLiomXdAuOA96x_xPm1WZGIfewX2gFqIyR", Some("2.8M")));
    assert!(r.playlists.iter().all(|p| p.cover.as_deref().is_some_and(|c| c.starts_with("https://")) && !p.author.is_empty()));
    // Vale para abrirla y para guardarla.
    assert_eq!(mp_sources::youtube::playlist_id(&p.id).as_ref(), Some(&p.id));
}

#[test]
fn album_fills_what_rows_leave_out() {
    let p = yt(FakeHttp::default().file("/browse", dir().join("album.json"))).album("MPREx").unwrap();
    assert_eq!((p.album.title.as_str(), p.album.artist.as_str(), p.album.kind.as_str()), ("アイドル", "YOASOBI", "Single"));
    assert_eq!(p.album.year.as_deref(), Some("2023"));
    assert_eq!(p.tracks.len(), 1);
    let t = &p.tracks[0];
    assert_eq!(t.artist_line(), "YOASOBI");
    assert_eq!(t.album.as_ref().unwrap().name, "アイドル");
    assert!(t.cover.is_some() && t.duration_ms.is_some());
}

#[test]
fn album_plays_the_song_and_not_its_video() {
    let page = || FakeHttp::default().file("/browse", dir().join("album-videoclip.json"));
    let list = std::fs::read(dir().join("album-videoclip-lista.json")).unwrap();
    let ids =
        |h| -> Vec<(String, bool)> { yt(h).album("MPREx").unwrap().tracks.into_iter().map(|t| (t.source.id, t.video)).collect() };
    let good = [("3NNhrqHZqlI".into(), false), ("5r365k5-lA8".into(), false), ("mepDzc9xyRw".into(), false)];
    assert_eq!(
        ids(FakeHttp::default().on("VLOLAK", Fake::Reply(200, list)).file("/browse", dir().join("album-videoclip.json"))),
        good
    );
    // Sin la lista, el álbum se ve igual.
    let old = ids(page());
    assert_eq!((old.len(), old[0].clone()), (3, ("SX_ViT4Ra7k".into(), true)));
    // La cabecera trae también la foto del artista: la portada es la del disco.
    let p = yt(page()).album("MPREx").unwrap();
    assert!(p.album.cover.as_deref().unwrap().contains("/Yiqnzq5SfMrNjf9X") && p.tracks.iter().all(|t| t.cover == p.album.cover));
}

#[test]
fn names_as_written_at_home() {
    let n = |f: &str, id: &str, lang| yt(FakeHttp::default().file("/next", dir().join(f))).names(id, lang).unwrap();
    assert_eq!(n("nombre-ja.json", "m2RxinPd0gQ", "ja").unwrap().artists, ["梅田サイファー"]);
    let k = n("nombre-ko.json", "eH6aQDDa0iU", "ko").unwrap();
    assert_eq!((k.title.as_str(), k.artists), ("십이월 이십오일의 고백", vec!["정승환".to_string()]));
    assert_eq!(n("nombre-ko.json", "otrootrootr", "ko"), None, "solo vale la respuesta de ese vídeo");
}

#[test]
fn artist() {
    let p = yt(FakeHttp::default().file("/browse", dir().join("artista.json"))).artist("UCx").unwrap();
    assert_eq!(p.artist.name, "YOASOBI");
    assert_eq!(p.top.len(), 5);
    assert!(p.all_songs.as_deref().unwrap().starts_with("OLAK"));
    assert!(!p.albums.is_empty() && !p.singles.is_empty());
    assert!(
        !p.videos.is_empty()
            && p.videos.iter().all(|t| t.video && t.source.id.len() == 11 && t.artist_line().contains("YOASOBI")),
        "{:?}",
        p.videos
    );
    assert!(
        p.albums.iter().chain(&p.singles).all(|a| a.id.starts_with("MPRE") && !a.title.is_empty() && a.artist == "YOASOBI"),
        "{:?}",
        p.albums
    );
}

#[test]
fn artist_says_who_listens_and_who_it_is() {
    let head = br#"{"header":{"musicImmersiveHeaderRenderer":{"title":{"runs":[{"text":"Grupo"}]},
        "description":{"runs":[{"text":"Un grupo de prueba."}]},"monthlyListenerCount":{"runs":[{"text":"32.8M monthly audience"}]}}}}"#;
    let p = yt(FakeHttp::default().on("/browse", Fake::Reply(200, head.to_vec()))).artist("UCx").unwrap();
    assert_eq!((p.listeners.as_deref(), p.about.as_deref()), (Some("32.8M"), Some("Un grupo de prueba.")));
}

#[test]
fn playlist_with_a_second_page() {
    let more = br#"{"onResponseReceivedActions":[{"appendContinuationItemsAction":{"continuationItems":[
        {"musicResponsiveListItemRenderer":{"playlistItemData":{"videoId":"aaaaaaaaaaa"},"flexColumns":[{"musicResponsiveListItemFlexColumnRenderer":{"text":{"runs":[{"text":"Otra"}]}}},{"musicResponsiveListItemFlexColumnRenderer":{"text":{"runs":[{"text":"Alguien"}]}}}]}},
        {"musicResponsiveListItemRenderer":{"musicItemRendererDisplayPolicy":"MUSIC_ITEM_RENDERER_DISPLAY_POLICY_GREY_OUT","flexColumns":[{"musicResponsiveListItemFlexColumnRenderer":{"text":{"runs":[{"text":"Borrada"}]}}}]}}
    ]}}]}"#;
    let h = FakeHttp::default().on("\"continuation\"", Fake::Reply(200, more.to_vec())).file("/browse", dir().join("lista.json"));
    let p = yt(h).playlist("PLFgquLnL59alCl_2TQvOiD5Vgm1hCaGSI").unwrap();
    assert_eq!(p.title, "Popular Music Videos");
    assert_eq!((p.tracks.len(), p.unavailable), (13, 1));
    assert_eq!(p.tracks[12].artist_line(), "Alguien");
    assert!(p.tracks[0].video, "son videoclips");
}

#[test]
fn failures_are_told_apart() {
    let k = |f| yt(FakeHttp::default().on("/search", f)).search("x", SearchKind::Songs).unwrap_err().kind;
    assert_eq!(k(Fake::Fail(ErrorKind::Offline)), ErrorKind::Offline);
    assert_eq!(k(Fake::Reply(500, vec![])), ErrorKind::Transient);
    assert_eq!(k(Fake::Reply(429, vec![])), ErrorKind::RateLimited);
    assert_eq!(k(Fake::Reply(403, b"<title>Sorry...</title>".to_vec())), ErrorKind::RateLimited);
    assert_eq!(k(Fake::Reply(200, b"<html>".to_vec())), ErrorKind::Outdated);
    assert_eq!(k(Fake::Reply(200, b"{}".to_vec())), ErrorKind::Outdated);
}

#[test]
fn a_block_stops_every_later_request() {
    let h = Arc::new(FakeHttp::default().on("/search", Fake::Reply(403, vec![])));
    let y = YouTube::new(h.clone(), Arc::new(Gate::open()));
    for _ in 0..5 {
        assert_eq!(y.search("x", SearchKind::Songs).unwrap_err().kind, ErrorKind::RateLimited);
    }
    assert_eq!(h.calls.load(Ordering::Relaxed), 1, "tras el bloqueo no se vuelve a molestar a YouTube");
}

#[test]
fn empty_search_asks_nothing() {
    assert!(yt(FakeHttp::default()).search("   ", SearchKind::Songs).unwrap().tracks.is_empty());
}

#[test]
fn songs_that_go_well_together() {
    let v = yt(FakeHttp::default().file("/next", dir().join("radio.json"))).related("m2RxinPd0gQ").unwrap();
    // Ella misma va la primera en su radio y no cuenta.
    assert_eq!(v.len(), 7);
    let t = &v[1];
    assert_eq!((t.title.as_str(), t.artists[0].name.as_str()), ("ちゅだい - Chxxai", "Creepy Nuts"));
    assert_eq!((t.album.as_ref().unwrap().name.as_str(), t.duration_ms, t.video), ("LEGION", Some(100_000), false));
    assert!(t.cover.as_ref().unwrap().ends_with("=w544-h544-l90-rj") && t.artists[0].id.is_some());
    assert_eq!(v[5].artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["GEMN", "Kento Nakajima", "Tatsuya Kitani"]);
    let none = yt(FakeHttp::default().on("/next", Fake::Reply(200, b"{}".to_vec()))).related("x");
    assert_eq!(none.unwrap_err().kind, ErrorKind::Unavailable);
}

#[test]
fn most_popular_now() {
    // La primera lista de éxitos lleva a sus canciones.
    let h = FakeHttp::default()
        .on("\"continuation\"", Fake::Reply(200, b"{}".to_vec()))
        .file("FEmusic_charts", dir().join("exitos.json"))
        .file("VLOLAK5uy_mzYnlaHgFOvLaxqIPnnouEr", dir().join("lista.json"));
    assert!(!yt(h).popular().unwrap().is_empty());
}

/// Con la forma de la respuesta real y texto inventado.
#[test]
fn lyrics_with_the_time_of_each_line() {
    let tabs = |id: &str| {
        serde_json::json!({"tabs": [{"tabRenderer": {"endpoint": {"browseEndpoint": {"browseId": id}}}}, {"tabRenderer": {"endpoint": {"browseEndpoint": {"browseId": "MPTRt_x"}}}}]}).to_string().into_bytes()
    };
    let line = |t: &str, a: u32, b: u32| serde_json::json!({"lyricLine": t, "cueRange": {"startTimeMilliseconds": a.to_string(), "endTimeMilliseconds": b.to_string(), "metadata": {"id": "0"}}});
    let page = |l: Vec<serde_json::Value>| {
        serde_json::json!({"contents": {"elementRenderer": {"newElement": {"type": {"componentType": {"model": {"timedLyricsModel": {"lyricsData": {"timedLyricsData": l, "sourceMessage": "Source: x"}}}}}}}}}).to_string().into_bytes()
    };
    let get = |id: &str, l| {
        let h = FakeHttp::default().on("/next", Fake::Reply(200, tabs(id))).on("/browse", Fake::Reply(200, page(l)));
        yt(h).lyrics("abc").unwrap()
    };
    let l =
        get("MPLYt_x", vec![line("♪", 0, 9530), line("la luna sale", 9530, 12070), line("♪ y se va ♪", 12070, 15000)]).unwrap();
    assert_eq!(
        l.iter().map(|l| (l.start_ms, l.end_ms, l.text.as_str())).collect::<Vec<_>>(),
        [(0, 9530, ""), (9530, 12070, "la luna sale"), (12070, 15000, "y se va")]
    );
    assert!(get("MPLYt_x", vec![line("♪", 0, 9530)]).is_none(), "solo música");
    assert!(get("MPLYt_x", vec![]).is_none(), "sin tiempos");
    assert!(get("UCx", vec![line("algo", 0, 1)]).is_none(), "sin letra");
}
