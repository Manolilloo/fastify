//! Reparte cada línea entre sus palabras cuando la letra solo dice cuándo empieza la línea.
//! Es un cálculo, no una medida: quien lo pinta lo sabe y lo enseña más suave.
//! Los números salen de comparar 19 canciones con tiempos reales por palabra: la mitad de las palabras cae a
//! menos de 0,18 s de la suya; a partes iguales, a 0,28.

use crate::{Line, Lyrics, Sync, Word, reading::read_line};
use mp_core::text::{fold, is_han, is_hangul, is_hiragana, is_katakana};

/// Una sílaba no dura más que esto al calcular el ritmo: lo demás es melodía sin voz.
const LONGEST: f32 = 600.0;

/// Pone tiempos aproximados dentro de las líneas que no los tienen. Falso si no hay nada que repartir.
pub fn spread(l: &mut Lyrics) -> bool {
    if l.sync != Sync::Line {
        return false;
    }
    let cut: Vec<Vec<(String, usize)>> = l.lines.iter().map(|x| pieces(&x.text, l.language.as_deref())).collect();
    let count = |p: &[(String, usize)]| p.iter().map(|x| x.1).sum::<usize>();
    let mut each: Vec<f32> = l
        .lines
        .iter()
        .zip(&cut)
        .filter(|(_, p)| count(p) >= 4)
        .filter_map(|(x, p)| Some((x.end_ms?.checked_sub(x.start_ms?)? as f32 / count(p) as f32).min(LONGEST)))
        .collect();
    if each.is_empty() {
        return false;
    }
    each.sort_by(f32::total_cmp);
    // El ritmo de la canción lo dan sus líneas más llenas, donde no sobra tiempo.
    let song = each[each.len() / 5] * 0.8;
    for (line, p) in l.lines.iter_mut().zip(cut) {
        line.words = share(line, p, song).unwrap_or_default();
    }
    true
}

fn share(line: &Line, p: Vec<(String, usize)>, song: f32) -> Option<Vec<Word>> {
    let (start, end) = (line.start_ms? as f32, line.end_ms? as f32);
    let n: usize = p.iter().map(|x| x.1).sum();
    if n == 0 || end <= start {
        return None;
    }
    // Al final de cada línea queda aire para respirar.
    let room = (end - start) / (n + 1) as f32;
    let step = room.min(song.powf(0.7) * room.powf(0.3));
    let mut at = start;
    Some(
        p.into_iter()
            .map(|(text, n)| {
                let from = at;
                at += step * n as f32;
                Word { text, start_ms: from.round() as u32, end_ms: at.round() as u32 }
            })
            .collect(),
    )
}

/// Los trozos de una línea y cuántas sílabas tiene cada uno. Juntos forman la línea exacta.
pub(crate) fn pieces(text: &str, language: Option<&str>) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = Vec::new();
    let mut push = |text: &str, n: usize| match out.last_mut() {
        // Los signos y espacios van con la palabra anterior; los de delante del todo, con la primera.
        Some(l) if n == 0 || l.1 == 0 => {
            l.0.push_str(text);
            l.1 += n;
        }
        _ => out.push((text.into(), n)),
    };
    match read_line(text, language, &[]).filter(|r| !r.pieces.is_empty()) {
        Some(r) => r.pieces.iter().for_each(|p| {
            push(&p.text, if p.latin.is_empty() || p.text.chars().any(is_hangul) { syllables(&p.text) } else { moras(&p.latin) })
        }),
        None => text.split_inclusive(char::is_whitespace).for_each(|w| push(w, syllables(w))),
    }
    out
}

/// Cuántas sílabas tiene una palabra, más o menos.
fn syllables(word: &str) -> usize {
    let (mut n, mut inside) = (0, false);
    for c in fold(word).chars() {
        let v = matches!(c, 'a' | 'e' | 'i' | 'o' | 'u' | 'y');
        let whole = is_hangul(c) || is_han(c) || is_hiragana(c) || is_katakana(c);
        n += (whole || (v && !inside)) as usize;
        inside = v;
    }
    n.max(word.chars().any(char::is_alphanumeric) as usize)
}

/// En japonés pasado a letras latinas, cada vocal es un golpe, y la «n» suelta también.
fn moras(latin: &str) -> usize {
    let c: Vec<char> = fold(latin).chars().collect();
    let vowel = |c: char| matches!(c, 'a' | 'e' | 'i' | 'o' | 'u');
    let alone = |i: usize| c[i] == 'n' && !c.get(i + 1).is_some_and(|n| vowel(*n) || *n == 'y');
    (0..c.len()).filter(|&i| vowel(c[i]) || alone(i)).count().max(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::parse_lrc;

    #[test]
    fn words_follow_the_line_and_leave_air() {
        let mut l = parse_lrc("[00:10.00]la luna sale despacio\n[00:12.00]y nadie la ve\n[00:30.00]fin de todo esto\n[00:32.00]");
        assert!(spread(&mut l));
        for x in l.lines.iter().filter(|x| !x.text.is_empty()) {
            assert_eq!(x.words.iter().map(|w| w.text.as_str()).collect::<String>(), x.text);
            assert_eq!(x.words[0].start_ms, x.start_ms.unwrap());
            assert!(x.words.windows(2).all(|w| w[0].end_ms == w[1].start_ms && w[0].start_ms < w[0].end_ms));
            assert!(x.words.last().unwrap().end_ms < x.end_ms.unwrap(), "acaba antes que la línea");
        }
        // Detrás de «y nadie la ve» hay 18 segundos: no se canta a cámara lenta.
        assert!(l.lines[1].words.last().unwrap().end_ms < 16_000, "{:?}", l.lines[1].words);
        assert_eq!(l.sync, Sync::Line, "sigue diciendo lo que es");
    }

    #[test]
    fn japanese_and_korean_go_by_their_sounds() {
        assert_eq!(pieces("夜空を見る", Some("ja")).iter().map(|p| p.1).sum::<usize>(), 6);
        assert_eq!(pieces("사랑해 정말", Some("ko")).iter().map(|p| p.1).sum::<usize>(), 5);
        assert_eq!(pieces("「夜」", Some("ja")).iter().map(|p| p.0.as_str()).collect::<String>(), "「夜」");
    }

    #[test]
    fn real_times_are_not_touched() {
        let mut l = parse_lrc("[00:01.00]<00:01.00>uno <00:01.40>dos <00:02.90>tres\n[00:05.00]<00:05.00>cuatro <00:05.90>cinco");
        let before = l.clone();
        assert!(l.sync > Sync::Line && !spread(&mut l) && l == before);
        assert!(!spread(&mut parse_lrc("sin tiempos\nninguno")));
    }
}
