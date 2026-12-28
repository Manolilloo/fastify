use mp_core::{
    AlbumRef, ArtistRef, SourceError, SourceRef, Track,
    matching::{Verdict, Wanted},
};
use mp_sources::{
    AlbumHit, AlbumPage, ArtistHit, ArtistPage, Catalog, PlaylistPage, SearchKind, SearchResults,
    import::{ArtistIds, Disc, deep, find, parse_file, quick, video_id},
};
use std::sync::Mutex;

#[test]
fn real_100_song_csv() {
    let l = parse_file("lista-100.csv", include_bytes!("../../../pruebas/lista-100.csv")).unwrap();
    assert_eq!((l.len(), l[0].entries.len(), l[0].skipped), (1, 100, 0));
    assert_eq!(l[0].name, "lista-100");
    let e = &l[0].entries[0].wanted;
    assert_eq!(
        (e.title.as_str(), e.artists[0].as_str(), e.duration_ms, e.isrc.as_deref()),
        ("Lemon", "Kenshi Yonezu", Some(256_000), Some("JPU901800227"))
    );
}

#[test]
fn exportify_and_its_variants() {
    let csv = "\u{feff}Track URI,Track Name,Album Name,Artist Name(s),Release Date,Duration (ms),Popularity\r\n\
        spotify:track:1,\"Hola, mundo\",Disco,\"Uno;Dos\",2020,200500,50\r\n\
        spotify:track:2,EARFQUAKE,IGOR,\"Tyler, The Creator\",2019,190066,80\r\n";
    let l = &parse_file("Mi lista.csv", csv.as_bytes()).unwrap()[0];
    assert_eq!(l.name, "Mi lista");
    assert_eq!(l.entries[0].wanted.title, "Hola, mundo");
    assert_eq!(l.entries[0].wanted.artists, ["Uno", "Dos"]);
    assert_eq!(l.entries[0].wanted.duration_ms, Some(200_500));
    assert_eq!(l.entries[1].wanted.artists[0], "Tyler, The Creator");
}

#[test]
fn several_playlists_in_one_csv() {
    let csv = "Track name,Artist name,Album,Playlist name,Type,ISRC\nA,X,,Verano,Playlist,ESX1\nB,X,,Invierno,Playlist,\nDisco,X,,Verano,Album,\n,X,,Verano,Playlist,\n";
    let l = parse_file("todo.csv", csv.as_bytes()).unwrap();
    assert_eq!(
        l.iter().map(|l| (l.name.as_str(), l.entries.len(), l.skipped)).collect::<Vec<_>>(),
        [("Verano", 1, 1), ("Invierno", 1, 0)]
    );
    assert_eq!(l[0].entries[0].wanted.isrc.as_deref(), Some("ESX1"));
}

#[test]
fn spanish_semicolons_and_old_encodings() {
    let l =
        &parse_file("x.csv", "Título;Artista;Álbum;Duración\nCorazón partío;Alejandro Sanz;Más;5:43\n".as_bytes()).unwrap()[0];
    assert_eq!((l.entries[0].wanted.title.as_str(), l.entries[0].wanted.duration_ms), ("Corazón partío", Some(343_000)));
    // Guardado por Excel en Windows-1252.
    let old: Vec<u8> = "Título;Artista\nCorazón;Sanz\n".chars().map(|c| c as u32 as u8).collect();
    assert_eq!(parse_file("x.csv", &old).unwrap()[0].entries[0].wanted.title, "Corazón");
    // UTF-16 con marca, como lo guarda el Bloc de notas en «Unicode».
    let wide: Vec<u8> = [0xFF, 0xFE]
        .into_iter()
        .chain("Title\tArtist\n夜に駆ける\tYOASOBI\n".encode_utf16().flat_map(u16::to_le_bytes))
        .collect();
    assert_eq!(parse_file("x.txt", &wide).unwrap()[0].entries[0].wanted.title, "夜に駆ける");
}

#[test]
fn m3u() {
    let m = "#EXTM3U\n#PLAYLIST:Coche\n#EXTINF:213,Rick Astley - Never Gonna Give You Up\nC:\\Música\\rick.mp3\n#EXTINF:-1,Algo\nhttps://www.youtube.com/watch?v=dQw4w9WgXcQ&t=3\nsubcarpeta/Artista - Canción.flac\n";
    let l = &parse_file("x.m3u8", m.as_bytes()).unwrap()[0];
    assert_eq!((l.name.as_str(), l.entries.len()), ("Coche", 3));
    assert_eq!(l.entries[0].wanted.duration_ms, Some(213_000));
    assert_eq!(l.entries[0].direct, Some(SourceRef::local("C:\\Música\\rick.mp3")));
    assert_eq!(l.entries[1].direct, Some(SourceRef::youtube("dQw4w9WgXcQ")));
    assert_eq!(l.entries[1].wanted.duration_ms, None);
    assert_eq!((l.entries[2].wanted.title.as_str(), l.entries[2].wanted.artists[0].as_str()), ("Canción", "Artista"));
}

#[test]
fn spotify_data_export() {
    let j = r#"{"playlists":[{"name":"Fiesta","items":[{"track":{"trackName":"T","artistName":"A","albumName":"D","trackUri":"spotify:track:1"}},{"track":null}]}]}"#;
    let l = &parse_file("Playlist1.json", j.as_bytes()).unwrap()[0];
    assert_eq!((l.name.as_str(), l.entries.len(), l.skipped), ("Fiesta", 1, 1));
    let j = r#"{"tracks":[{"artist":"A","album":"D","track":"T","uri":"x"}],"albums":[]}"#;
    assert_eq!(parse_file("YourLibrary.json", j.as_bytes()).unwrap()[0].entries[0].wanted.title, "T");
}

#[test]
fn plain_text_and_garbage() {
    let l = &parse_file("x.txt", "YOASOBI - アイドル\n\nhttps://youtu.be/dQw4w9WgXcQ\n".as_bytes()).unwrap()[0];
    assert_eq!((l.entries[0].wanted.title.as_str(), l.entries.len()), ("アイドル", 2));
    assert!(parse_file("x.csv", b"").is_err());
    assert!(parse_file("x.json", b"{\"a\":").is_err());
    assert!(parse_file("x.json", b"{\"a\":1}").is_err());
    assert!(parse_file("x.csv", b"col1,col2,col3\n1,2,3\n").unwrap_err().0.contains("columna"));
    assert_eq!(video_id("https://example.com/watch?v=dQw4w9WgXcQ"), None);
}

// ---- encontrar ----

#[derive(Default)]
struct Shop {
    songs: Vec<Track>,
    artists: Vec<(&'static str, &'static str)>,
    videos: Vec<Track>,
    album: Vec<Track>,
    asked: Mutex<Vec<String>>,
}

impl Catalog for Shop {
    fn search(&self, q: &str, kind: SearchKind) -> Result<SearchResults, SourceError> {
        self.asked.lock().unwrap().push(format!("{kind:?}: {q}"));
        Ok(match kind {
            SearchKind::Songs => SearchResults { tracks: self.songs.clone(), ..Default::default() },
            SearchKind::Artists => SearchResults {
                artists: self
                    .artists
                    .iter()
                    .filter(|a| a.0 == q)
                    .map(|a| ArtistHit { id: a.1.into(), name: a.0.into(), cover: None })
                    .collect(),
                ..Default::default()
            },
            SearchKind::Videos => SearchResults { tracks: self.videos.clone(), ..Default::default() },
            SearchKind::Albums if !self.album.is_empty() => SearchResults { albums: vec![self.disc()], ..Default::default() },
            _ => SearchResults::default(),
        })
    }
    fn album(&self, _: &str) -> Result<AlbumPage, SourceError> {
        Ok(AlbumPage { album: self.disc(), tracks: self.album.clone() })
    }
    fn artist(&self, _: &str) -> Result<ArtistPage, SourceError> {
        unimplemented!()
    }
    fn playlist(&self, _: &str) -> Result<PlaylistPage, SourceError> {
        unimplemented!()
    }
}

impl Shop {
    fn disc(&self) -> AlbumHit {
        AlbumHit { id: "MPR".into(), title: "映画サントラ".into(), artist: "林ゆうき".into(), ..Default::default() }
    }
}

fn song(id: &str, title: &str, artist: &str, aid: &str, album: &str, s: u32) -> Track {
    Track {
        title: title.into(),
        artists: vec![ArtistRef { name: artist.into(), id: Some(aid.into()) }],
        album: Some(AlbumRef { name: album.into(), id: None }),
        duration_ms: Some(s * 1000),
        isrc: None,
        cover: None,
        source: SourceRef::youtube(id),
        video: false,
    }
}
fn want(title: &str, artist: &str, s: u32) -> Wanted {
    Wanted { title: title.into(), artists: vec![artist.into()], duration_ms: Some(s * 1000), ..Default::default() }
}

#[test]
fn picks_the_studio_version() {
    let shop = Shop {
        songs: vec![
            song("live", "アイドル (Live)", "YOASOBI", "UC1", "Dome", 288),
            song("en", "Idol", "YOASOBI", "UC1", "Idol", 214),
            song("ok", "アイドル", "YOASOBI", "UC1", "アイドル", 214),
        ],
        ..Default::default()
    };
    let f = find(&shop, &want("アイドル", "YOASOBI", 213), &ArtistIds::default()).unwrap();
    assert_eq!((f.verdict, f.candidates[0].track.source.id.as_str()), (Verdict::Sure, "ok"));
}

#[test]
fn only_a_live_version_goes_to_review() {
    let shop = Shop { songs: vec![song("live", "Canción (En directo)", "Grupo", "UC1", "Gira", 200)], ..Default::default() };
    let f = find(&shop, &want("Canción", "Grupo", 200), &ArtistIds::default()).unwrap();
    assert_eq!(f.verdict, Verdict::Doubtful);
    assert!(f.candidates[0].reasons[0].contains("directo"));
}

#[test]
fn same_artist_in_another_alphabet() {
    let shop = Shop {
        songs: vec![song("ok", "Lemon", "米津玄師", "UCk", "Lemon", 256)],
        artists: vec![("Kenshi Yonezu", "UCk"), ("Otro", "UCz")],
        ..Default::default()
    };
    let ids = ArtistIds::default();
    assert_eq!(find(&shop, &want("Lemon", "Kenshi Yonezu", 256), &ids).unwrap().verdict, Verdict::Sure);
    assert_eq!(find(&shop, &want("Lemon", "Otro", 256), &ids).unwrap().verdict, Verdict::Doubtful);
    // El nombre ya comprobado no se vuelve a preguntar.
    find(&shop, &want("Lemon", "Kenshi Yonezu", 256), &ids).unwrap();
    assert_eq!(shop.asked.lock().unwrap().iter().filter(|q| q.as_str() == "Artists: Kenshi Yonezu").count(), 1);
}

#[test]
fn isrc_is_trusted_only_when_the_rest_agrees() {
    let w = Wanted { isrc: Some("JPX".into()), ..want("Uchiagehanabi", "Kenshi Yonezu", 259) };
    // Título en japonés y artista igual: con el código, es ella.
    let good = Shop { songs: vec![song("ok", "打上花火", "Kenshi Yonezu", "UC1", "BOOTLEG", 260)], ..Default::default() };
    let f = find(&good, &w, &ArtistIds::default()).unwrap();
    assert_eq!((f.verdict, good.asked.lock().unwrap().len()), (Verdict::Sure, 1));
    // Lo que devuelve cuando no tiene el código: cualquier cosa.
    let junk = Shop { songs: vec![song("no", "Khanabadosh", "Akhil", "UC2", "Khanabadosh", 259)], ..Default::default() };
    assert_eq!(find(&junk, &w, &ArtistIds::default()).unwrap().verdict, Verdict::No);
}

#[test]
fn a_song_with_another_name_is_found_by_its_place_in_the_album() {
    let shop = Shop {
        songs: vec![song("no", "My☆Hero", "Yuki Hayashi", "UC1", "Otro", 183)],
        album: vec![
            song("a", "作戦開始!", "林ゆうき", "UC1", "映画サントラ", 146),
            song("b", "A組、救助へ出動!", "林ゆうき", "UC1", "映画サントラ", 125),
            song("c", "キメラ", "林ゆうき", "UC1", "映画サントラ", 125),
        ],
        ..Default::default()
    };
    let w = Wanted { aliases: vec!["林ゆうき".into()], ..want("Class 1-A, Heading Out!", "Yuki Hayashi", 125) };
    let ids = ArtistIds::default();
    let look = |w: &Wanted, track| {
        let d = Disc { name: "Heroes Rising (Soundtrack)".into(), track };
        deep(&shop, w, &ids, Some(&d), quick(&shop, w, &ids).unwrap()).unwrap()
    };
    let f = look(&w, Some(2));
    assert_eq!((f.verdict, f.candidates[0].track.source.id.as_str()), (Verdict::Sure, "b"));
    // Dos duran lo mismo y no se sabe cuál es: no se adivina.
    assert_ne!(look(&w, None).verdict, Verdict::Sure);
    // El mismo sitio en el disco de otro no vale.
    assert_ne!(look(&want("Class 1-A, Heading Out!", "Otra Persona", 125), Some(2)).verdict, Verdict::Sure);
}

#[test]
fn the_artists_own_clip_is_better_than_nothing() {
    let clip = |title: &str, artist: &str, s| Track { video: true, ..song("mv", title, artist, "UC1", "", s) };
    let shop = |v| Shop { videos: vec![v], ..Default::default() };
    let look = |v| find(&shop(v), &want("まなざしは光", "Tatsuya Kitani", 207), &ArtistIds::default()).unwrap().verdict;
    assert_eq!(look(clip("まなざしは光", "Tatsuya Kitani", 214)), Verdict::Sure);
    assert_eq!(look(clip("まなざしは光 (Live)", "Tatsuya Kitani", 207)), Verdict::Doubtful);
    assert_eq!(look(clip("まなざしは光", "Tatsuya Kitani", 230)), Verdict::Doubtful);
}

#[test]
fn something_alike_is_shown_instead_of_losing_the_song() {
    let shop =
        Shop { songs: vec![song("long", "メガネを外して", "noa", "UC1", "Lose the frames", 190)], ..Default::default() };
    let f = find(&shop, &want("メガネを外して - OPver", "noa", 91), &ArtistIds::default()).unwrap();
    assert_eq!((f.verdict, f.candidates.len()), (Verdict::Doubtful, 1));
}

#[test]
fn a_list_does_not_ask_twice_for_what_it_has_already_seen() {
    let shop = Shop {
        songs: vec![
            song("a", "Una", "Grupo", "UC1", "Disco", 200),
            song("b", "Otra", "Grupo", "UC1", "Disco", 180),
            song("c", "Otra (Live)", "Grupo", "UC1", "Gira", 180),
        ],
        ..Default::default()
    };
    let ids = ArtistIds::remembering();
    let id = |t: &str, s| find(&shop, &want(t, "Grupo", s), &ids).unwrap().candidates[0].track.source.id.clone();
    assert_eq!((id("Una", 200), id("Otra", 180)), ("a".into(), "b".into()));
    assert_eq!(shop.asked.lock().unwrap().len(), 1);
}

#[test]
fn a_group_with_guests_in_another_alphabet() {
    let shop = Shop {
        songs: vec![song("ok", "FLOOR KILLER (feat. peko)", "UMEDA CYPHER", "UCu", "FLOOR KILLER", 185)],
        artists: vec![("梅田サイファー", "UCu")],
        ..Default::default()
    };
    let w = Wanted { artists: vec!["梅田サイファー".into(), "peko".into()], ..want("FLOOR KILLER", "", 184) };
    assert_eq!(find(&shop, &w, &ArtistIds::default()).unwrap().verdict, Verdict::Sure);
}
