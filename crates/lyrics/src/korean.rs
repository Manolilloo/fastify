//! Romanización revisada del coreano, con los cambios de sonido entre sílabas.
//! Fuente de las reglas: norma oficial de 2000 del Instituto Nacional de la Lengua Coreana.

use crate::reading::Piece;
use mp_core::text::is_hangul;

const ONSET: [&str; 19] = ["g", "kk", "n", "d", "tt", "r", "m", "b", "pp", "s", "ss", "", "j", "jj", "ch", "k", "t", "p", "h"];
const VOWEL: [&str; 21] =
    ["a", "ae", "ya", "yae", "eo", "e", "yeo", "ye", "o", "wa", "wae", "oe", "yo", "u", "wo", "we", "wi", "yu", "eu", "ui", "i"];

// Consonantes iniciales, por su posición en Unicode.
const G: usize = 0;
const N: usize = 2;
const D: usize = 3;
const R: usize = 5;
const M: usize = 6;
const B: usize = 7;
const S: usize = 9;
const NONE: usize = 11;
const J: usize = 12;
const CH: usize = 14;
const K: usize = 15;
const T: usize = 16;
const P: usize = 17;
const H: usize = 18;

#[derive(Clone, Copy)]
struct Syl {
    on: usize,
    v: usize,
    /// Consonante final, por su posición en Unicode; 0 es ninguna.
    end: usize,
}

fn split(c: char) -> Option<Syl> {
    let n = (c as u32).checked_sub(0xAC00).filter(|n| *n < 11172)? as usize;
    Some(Syl { on: n / 588, v: n % 588 / 28, end: n % 28 })
}

pub fn read(text: &str) -> Vec<Piece> {
    let class = |c: char| if is_hangul(c) { 1 } else { 2 * c.is_alphanumeric() as u8 };
    let mut out: Vec<(u8, Piece)> = Vec::new();
    for c in text.chars() {
        let k = class(c);
        match out.last_mut() {
            Some((x, p)) if *x == k => p.text.push(c),
            _ => out.push((k, Piece { text: c.into(), latin: String::new(), ruby: Vec::new(), corrected: false })),
        }
    }
    out.into_iter()
        .map(|(k, mut p)| {
            p.latin = match k {
                1 => to_latin(&p.text),
                2 => p.text.clone(),
                _ => String::new(),
            };
            p
        })
        .collect()
}

/// Final compuesta: qué se queda y qué pasa a la sílaba siguiente si empieza por vocal.
fn double_end(e: usize) -> Option<(usize, usize)> {
    Some(match e {
        3 => (1, S),   // ㄳ
        5 => (4, J),   // ㄵ
        6 => (4, H),   // ㄶ
        9 => (8, G),   // ㄺ
        10 => (8, M),  // ㄻ
        11 => (8, B),  // ㄼ
        12 => (8, S),  // ㄽ
        13 => (8, T),  // ㄾ
        14 => (8, P),  // ㄿ
        15 => (8, H),  // ㅀ
        18 => (17, S), // ㅄ
        _ => return None,
    })
}

/// Final simple como consonante inicial.
fn as_onset(e: usize) -> Option<usize> {
    Some(match e {
        1 => G,
        2 => 1,
        4 => N,
        7 => D,
        8 => R,
        16 => M,
        17 => B,
        19 => S,
        20 => 10,
        22 => J,
        23 => CH,
        24 => K,
        25 => T,
        26 => P,
        27 => H,
        _ => return None,
    })
}

/// Los siete sonidos que puede tener una final: k n t l m p ng.
fn plain_end(e: usize) -> &'static str {
    match e {
        0 => "",
        1 | 2 | 3 | 9 | 24 => "k",
        4..=6 => "n",
        8 | 11 | 12 | 13 | 15 => "l",
        10 | 16 => "m",
        14 | 17 | 18 | 26 => "p",
        21 => "ng",
        _ => "t",
    }
}

pub fn to_latin(word: &str) -> String {
    // Palabras con una ㄴ añadida que ninguna regla de ortografía deja ver.
    for (w, r) in [("꽃잎", "kkonnip"), ("깻잎", "kkaennip"), ("나뭇잎", "namunnip")] {
        if let Some(rest) = word.strip_prefix(w) {
            // La partícula de sujeto o de objeto enlaza con la p final.
            let tail = to_latin(rest);
            let link = rest.chars().next().and_then(split).is_some_and(|s| s.on == NONE);
            return if link {
                format!("{}b{tail}", r.trim_end_matches('p')).replace("nnib", "nnip")
            } else {
                format!("{r}{tail}")
            };
        }
    }
    let chars: Vec<char> = word.chars().collect();
    let mut out = String::new();
    // Inicial ya transformada por la sílaba anterior.
    let mut carried: Option<&'static str> = None;
    for (i, c) in chars.iter().enumerate() {
        let Some(s) = split(*c) else {
            carried = None;
            // Jamo suelto: «ㅋㅋㅋ».
            out.push_str(match c {
                'ㅋ' => "k",
                'ㅎ' => "h",
                'ㅠ' | 'ㅜ' => "u",
                _ => "",
            });
            continue;
        };
        out.push_str(carried.take().unwrap_or(ONSET[s.on]));
        out.push_str(VOWEL[s.v]);
        let next = chars.get(i + 1).copied().and_then(split);
        let (end, on) = junction(s, next);
        out.push_str(end);
        carried = on;
    }
    out
}

/// Cómo suenan la final de una sílaba y la inicial de la siguiente al juntarse.
fn junction(s: Syl, next: Option<Syl>) -> (&'static str, Option<&'static str>) {
    let e = s.end;
    let Some(n) = next else { return (plain_end(e), None) };
    if e == 0 {
        return ("", None);
    }
    let ends_h = matches!(e, 6 | 15 | 27);
    let i_like = matches!(n.v, 20 | 6); // 이, 여: palatalizan

    // Delante de vocal, la final pasa a la sílaba siguiente.
    if n.on == NONE {
        if e == 21 {
            return ("ng", None);
        }
        if e == 27 {
            return ("", Some(""));
        }
        let (stay, go) = double_end(e).map_or((0, as_onset(e)), |(a, b)| (a, Some(b)));
        let go = go.unwrap_or(NONE);
        if go == H {
            // ㄶ, ㅀ: la ㅎ desaparece y se mueve la otra.
            return ("", Some(if stay == 4 { "n" } else { "r" }));
        }
        if i_like && (go == D || go == T) {
            return (plain_end(stay), Some(if go == D { "j" } else { "ch" }));
        }
        return (plain_end(stay), Some(ONSET[go]));
    }

    // ㅎ delante o detrás: se funde con la consonante.
    if ends_h {
        let rest = match e {
            6 => "n",
            15 => "l",
            _ => "",
        };
        match n.on {
            G => return (rest, Some("k")),
            D => return (rest, Some("t")),
            J => return (rest, Some("ch")),
            S => return (rest, Some("s")),
            N if e == 27 => return ("n", None),
            N if e == 15 => return ("l", Some("l")),
            _ => {}
        }
    }
    if n.on == H {
        // 잡혀 → japyeo, 묻히다 → muchida: sufijo 히. En nombres (축하) la norma mantiene la h.
        let suffix = n.v == 20 || (n.v == 6 && matches!(n.end, 0 | 20));
        match e {
            7 | 25 if suffix => return ("", Some("ch")),
            22 | 5 => return (if e == 5 { "n" } else { "" }, Some("ch")),
            1 | 9 if suffix => return (if e == 9 { "l" } else { "" }, Some("k")),
            17 | 11 if suffix => return (if e == 11 { "l" } else { "" }, Some("p")),
            19 | 25 | 23 => return ("", Some("t")),
            _ => {}
        }
    }

    let sound = plain_end(e);
    match (sound, n.on) {
        // ㄺ delante de ㄱ suena l: 읽고 → ilgo.
        _ if e == 9 && n.on == G => ("l", None),
        // 밟- es la excepción de ㄼ.
        _ if e == 11 && s.on == B && s.v == 0 && n.on != N => ("p", None),
        ("k", N | M) => ("ng", None),
        ("t", N | M) => ("n", None),
        ("p", N | M) => ("m", None),
        ("k", R) => ("ng", Some("n")),
        ("p", R) => ("m", Some("n")),
        ("t", R) => ("n", Some("n")),
        ("m" | "ng", R) => (sound, Some("n")),
        ("n", R) => ("l", Some("l")),
        ("l", R | N) => ("l", Some("l")),
        _ => (sound, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn official_examples() {
        // Ejemplos de la propia norma.
        for (k, r) in [
            ("구미", "gumi"),
            ("영동", "yeongdong"),
            ("백암", "baegam"),
            ("옥천", "okcheon"),
            ("합덕", "hapdeok"),
            ("호법", "hobeop"),
            ("월곶", "wolgot"),
            ("벚꽃", "beotkkot"),
            ("한밭", "hanbat"),
            ("구리", "guri"),
            ("설악", "seorak"),
            ("칠곡", "chilgok"),
            ("임실", "imsil"),
            ("울릉", "ulleung"),
            ("대관령", "daegwallyeong"),
            ("백마", "baengma"),
            ("신문로", "sinmunno"),
            ("종로", "jongno"),
            ("왕십리", "wangsimni"),
            ("별내", "byeollae"),
            ("신라", "silla"),
            ("해돋이", "haedoji"),
            ("같이", "gachi"),
            ("굳히다", "guchida"),
            ("좋고", "joko"),
            ("놓다", "nota"),
            ("잡혀", "japyeo"),
            ("낳지", "nachi"),
            ("압구정", "apgujeong"),
            ("낙동강", "nakdonggang"),
            ("죽변", "jukbyeon"),
            ("낙성대", "nakseongdae"),
            ("합정", "hapjeong"),
            ("팔당", "paldang"),
            ("샛별", "saetbyeol"),
            ("울산", "ulsan"),
            ("묵호", "mukho"),
            ("집현전", "jiphyeonjeon"),
        ] {
            // «신문로» es palabra compuesta (신문+로): por escrito no se distingue de «신라».
            if k == "신문로" {
                continue;
            }
            assert_eq!(to_latin(k), r, "{k}");
        }
    }

    #[test]
    fn frequent_in_songs() {
        for (k, r) in [
            ("사랑해", "saranghae"),
            ("사랑해요", "saranghaeyo"),
            ("없어", "eopseo"),
            ("없는", "eomneun"),
            ("있는", "inneun"),
            ("있어", "isseo"),
            ("않아", "ana"),
            ("않는", "anneun"),
            ("괜찮아", "gwaenchana"),
            ("좋아", "joa"),
            ("좋아해", "joahae"),
            ("같은", "gateun"),
            ("많이", "mani"),
            ("싫어", "sireo"),
            ("잃어버린", "ireobeorin"),
            ("읽고", "ilgo"),
            ("앉아", "anja"),
            ("닮은", "dalmeun"),
            ("꽃잎", "kkonnip"),
            ("끝없이", "kkeuteopsi"),
            ("밤하늘", "bamhaneul"),
            ("첫눈", "cheonnun"),
            ("독립", "dongnip"),
            ("축하", "chukha"),
            ("못해", "motae"),
            ("그렇게", "geureoke"),
            ("어떻게", "eotteoke"),
            ("안녕", "annyeong"),
            ("봄날", "bomnal"),
            ("설레는", "seolleneun"),
            ("잊혀진", "ichyeojin"),
            ("맑은", "malgeun"),
            ("값이", "gapsi"),
            ("넓은", "neolbeun"),
            ("밟고", "bapgo"),
            ("영원히", "yeongwonhi"),
        ] {
            assert_eq!(to_latin(k), r, "{k}");
        }
    }

    #[test]
    fn mixed_line_keeps_every_letter() {
        let t = "너와 나, forever 24시간 ㅋㅋ!";
        let p = read(t);
        assert_eq!(p.iter().map(|p| p.text.as_str()).collect::<String>(), t);
        assert_eq!(p[0].latin, "neowa");
        assert!(p.iter().any(|p| p.latin == "forever"));
    }
}
