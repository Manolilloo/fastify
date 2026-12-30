//! El oído fino: afina una letra ya colocada por `align` con lo que se canta en cada instante, que lo dice
//! `fastify-voz` tras apartar la voz de la música. La letra se deletrea en latinas y se busca, en orden, dónde suena
//! cada una.

use crate::{Line, Lyrics, reading::read_line};
use mp_core::text::fold;

/// Milisegundos de cada instante, y lo que tarda en notarse un sonido.
const FRAME: f32 = 20.0;
const LATE: f32 = 14.0;
/// Las clases del modelo, en su orden. La primera es «nada».
const LETTERS: &str = "-aienoutsrmkldghybpwcvjzf'qx";
/// Se busca por tramos: la letra ya viene casi en su sitio.
const WINDOW: u32 = 20_000;
const MARGIN: u32 = 1_000;
const LONGEST: u32 = 15_000;
/// Con esta seguridad media en una línea, manda lo que se oye aquí.
const SURE: f32 = 0.25;
/// Con menos, solo se le hace caso a medias, y si no se aleja más que esto.
const NEAR: f32 = 150.0;
const NEVER: f32 = -1e9;

/// Lo que suena en cada instante: el logaritmo de lo probable de cada letra.
pub struct Sounds {
    frames: usize,
    odds: Vec<f32>,
}

impl Sounds {
    /// Lee lo que deja `fastify-voz`. `None` si está cortado o no es suyo.
    pub fn read(data: &[u8]) -> Option<Self> {
        let mut words = data.as_chunks::<4>().0.iter().copied();
        let mut int = || words.next().map(i32::from_le_bytes).and_then(|x| usize::try_from(x).ok());
        let (frames, classes) = (int()?, int()?);
        let odds: Vec<f32> = words.map(f32::from_le_bytes).collect();
        let right = classes == LETTERS.len() && frames > 0 && frames.checked_mul(classes) == Some(odds.len());
        (right && odds.iter().all(|x| x.is_finite())).then_some(Self { frames, odds })
    }
    fn at(&self, t: usize, class: u8) -> f32 {
        // Lo de entre líneas puede ser cualquier cosa.
        if class == ANY { 0.0 } else { self.odds[t * LETTERS.len() + usize::from(class)] }
    }
}

const NOTHING: u8 = 0;
const ANY: u8 = u8::MAX;

/// La misma letra, con cada palabra donde se oye. `l` tiene que traer ya tiempos por palabra.
pub fn refine(l: &Lyrics, sounds: &Sounds) -> Lyrics {
    let mut out = l.clone();
    for (from, to, lines) in windows(l) {
        let (a, b) = ((from as f32 / FRAME) as usize, ((to as f32 / FRAME) as usize).min(sounds.frames));
        if a >= b {
            continue;
        }
        let mut tokens = vec![(ANY, None)];
        for i in lines {
            for (k, word) in spell(&l.lines[i], l.language.as_deref()).into_iter().enumerate() {
                tokens.extend(word.into_iter().map(|c| (c, Some((i, k)))));
            }
            tokens.push((ANY, None));
        }
        let Some(heard) = path(&tokens, sounds, a, b) else { continue };
        // De cada palabra: dónde empieza y acaba, y con cuánta seguridad.
        let mut words: Vec<Said> = Vec::new();
        for (&(_, own), (s, e, p)) in tokens.iter().zip(heard) {
            let Some(own) = own else { continue };
            let (s, e) = ((a + s) as f32 * FRAME, (a + e) as f32 * FRAME);
            match words.last_mut().filter(|w| w.0 == own) {
                Some(w) => {
                    w.2 = e;
                    w.3.push(p);
                }
                None => words.push((own, s, e, vec![p])),
            }
        }
        for line in words.chunk_by(|x, y| x.0.0 == y.0.0) {
            place(&mut out.lines[line[0].0.0], line);
        }
    }
    out
}

/// Una palabra oída: cuál es (línea y palabra), dónde empieza y acaba, y lo segura que es cada letra.
type Said = ((usize, usize), f32, f32, Vec<f32>);

/// Junta lo que decía la línea con lo oído aquí.
fn place(line: &mut Line, heard: &[Said]) {
    let each = heard.iter().map(|w| w.3.iter().sum::<f32>() / w.3.len() as f32);
    let sure = each.sum::<f32>() / heard.len() as f32 >= SURE;
    for (own, s, e, _) in heard {
        let w = &mut line.words[own.1];
        let (now, was) = ((s - LATE).max(0.0), w.start_ms as f32);
        if sure {
            (w.start_ms, w.end_ms) = (now as u32, *e as u32);
        } else if (now - was).abs() <= NEAR {
            w.start_ms = ((now + was) / 2.0) as u32;
        }
    }
    // En orden, y ninguna acaba después de empezar la siguiente.
    let mut last = 0;
    for w in &mut line.words {
        w.start_ms = w.start_ms.max(last);
        w.end_ms = w.end_ms.max(w.start_ms + 40);
        last = w.start_ms;
    }
    for i in 1..line.words.len() {
        let next = line.words[i].start_ms;
        let w = &mut line.words[i - 1];
        w.end_ms = w.end_ms.min(next).max(w.start_ms);
    }
    line.start_ms = line.words.first().map(|w| w.start_ms).or(line.start_ms);
}

/// Tramos de hasta 20 s con sus líneas.
fn windows(l: &Lyrics) -> Vec<(u32, u32, Vec<usize>)> {
    let mut out: Vec<(u32, u32, Vec<usize>)> = Vec::new();
    for (i, x) in l.lines.iter().enumerate() {
        let (Some(first), Some(end)) = (x.words.first(), x.words.iter().map(|w| w.end_ms).max()) else { continue };
        let end = end.min(first.start_ms + LONGEST) + MARGIN;
        match out.last_mut() {
            Some(w) if end <= w.0 + WINDOW => {
                w.1 = w.1.max(end);
                w.2.push(i);
            }
            _ => out.push((first.start_ms.saturating_sub(MARGIN), end, vec![i])),
        }
    }
    out
}

/// Las letras latinas de cada palabra, como clases del modelo.
fn spell(line: &Line, language: Option<&str>) -> Vec<Vec<u8>> {
    let plain = |s: &str| -> Vec<u8> {
        // El apóstrofo es un sonido más del modelo, y `fold` lo quita.
        let c = s.split(['\'', '’']).map(fold).collect::<Vec<_>>().join("'");
        c.chars().filter(|c| *c != '-').filter_map(|c| LETTERS.find(c)).filter_map(|i| u8::try_from(i).ok()).collect()
    };
    let text: String = line.words.iter().map(|w| w.text.as_str()).collect();
    let Some(read) = read_line(&text, language, &[]) else { return line.words.iter().map(|w| plain(&w.text)).collect() };
    // Lo que se lee puede estar cortado en otros sitios que las palabras: sus letras se reparten por lo que ocupa.
    let mut all = Vec::new();
    let mut at = 0;
    for p in read.pieces {
        let n = p.text.chars().count();
        let mut c = plain(&p.latin);
        if c.is_empty() {
            c = plain(&p.text);
        }
        let many = c.len();
        all.extend(c.into_iter().enumerate().map(|(k, c)| (at + k * n / many, c)));
        at += n;
    }
    let mut from = 0;
    line.words
        .iter()
        .map(|w| {
            let to = from + w.text.chars().count();
            let mine = all.iter().filter(|(k, _)| (from..to).contains(k)).map(|x| x.1).collect();
            from = to;
            mine
        })
        .collect()
}

/// Por dónde pasa cada letra, en orden, entre los instantes `a` y `b`: cuándo empieza, cuándo acaba y lo segura que es.
/// Entre dos letras puede no sonar nada; entre dos iguales, tiene que haber un hueco.
fn path(tokens: &[(u8, Option<(usize, usize)>)], sounds: &Sounds, a: usize, b: usize) -> Option<Vec<(usize, usize, f32)>> {
    let (n, frames) = (tokens.len() * 2 + 1, b - a);
    let class = |s: usize| if s % 2 == 1 { tokens[s / 2].0 } else { NOTHING };
    // Pares: silencio. Impares: letras.
    let mut best = vec![NEVER; n];
    let mut from = vec![0u8; n * frames];
    for t in 0..frames {
        for s in (0..n).rev() {
            let mut top = (best[s], 0u8);
            if s > 0 && best[s - 1] > top.0 {
                top = (best[s - 1], 1);
            }
            if s > 1 && s % 2 == 1 && class(s) != class(s - 2) && best[s - 2] > top.0 {
                top = (best[s - 2], 2);
            }
            if t == 0 {
                top = (if s < 2 { 0.0 } else { NEVER }, 0);
            }
            best[s] = if top.0 <= NEVER / 2.0 { NEVER } else { top.0 + sounds.at(a + t, class(s)) };
            from[t * n + s] = top.1;
        }
    }
    let mut s = if best[n - 1] >= best[n - 2] { n - 1 } else { n - 2 };
    if best[s] <= NEVER / 2.0 {
        return None;
    }
    let mut out = vec![(0, 0, 0.0f32); tokens.len()];
    for t in (0..frames).rev() {
        if s % 2 == 1 {
            let x = &mut out[s / 2];
            if x.1 == 0 {
                x.1 = t + 1;
            }
            x.0 = t;
            x.2 += sounds.at(a + t, class(s)).exp();
        }
        s -= usize::from(from[t * n + s]);
    }
    for x in &mut out {
        x.2 /= (x.1 - x.0).max(1) as f32;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Sync, Word};

    /// Dos líneas inventadas, con cada palabra corrida `off` ms de donde se canta.
    fn song(off: i32) -> Lyrics {
        let line = |at: i32| {
            let words = ["casa ", "roja ", "del ", "río"].iter().enumerate().map(|(k, w)| {
                let s = (at + k as i32 * 700 + off * if k % 2 == 0 { 1 } else { -1 }) as u32;
                Word { text: (*w).into(), start_ms: s, end_ms: s + 400 }
            });
            let words: Vec<Word> = words.collect();
            Line { start_ms: Some(words[0].start_ms), text: "casa roja del río".into(), words, ..Default::default() }
        };
        Lyrics { lines: vec![line(2_000), line(6_000)], language: Some("es".into()), sync: Sync::Word, ..Default::default() }
    }
    /// Lo que se oiría con cada letra de esa canción en su sitio, con la voz más o menos clara.
    fn sung(clear: f32) -> Sounds {
        let l = song(0);
        let (n, frames) = (LETTERS.len(), 500);
        let mut p = vec![(1.0 - clear) / n as f32; n * frames];
        let mut loud = vec![NOTHING; frames];
        for w in l.lines.iter().flat_map(|x| &x.words) {
            for (k, c) in fold(&w.text).trim().chars().enumerate() {
                loud[w.start_ms as usize / 20 + k * 3] = LETTERS.find(c).unwrap() as u8;
            }
        }
        for (t, c) in loud.iter().enumerate() {
            p[t * n + usize::from(*c)] += clear;
        }
        let mut data: Vec<u8> = [frames as i32, n as i32].iter().flat_map(|x| x.to_le_bytes()).collect();
        data.extend(p.iter().flat_map(|x| x.ln().to_le_bytes()));
        Sounds::read(&data).unwrap()
    }
    fn far(a: &Lyrics, b: &Lyrics) -> u32 {
        let all = |l: &Lyrics| l.lines.iter().flat_map(|x| x.words.iter().map(|w| w.start_ms)).collect::<Vec<_>>();
        all(a).into_iter().zip(all(b)).map(|(x, y)| x.abs_diff(y)).max().unwrap()
    }

    #[test]
    fn words_go_where_they_are_heard() {
        for off in [-300, -90, 0, 250] {
            let out = refine(&song(off), &sung(0.9));
            assert!(far(&out, &song(0)) <= 30, "{off}: {:?}", out.lines[1]);
            for x in &out.lines {
                assert!(x.words.windows(2).all(|w| w[0].end_ms <= w[1].start_ms));
                assert_eq!(x.start_ms, Some(x.words[0].start_ms));
            }
        }
    }

    #[test]
    fn a_doubtful_ear_does_not_drag_the_words() {
        let out = refine(&song(100), &sung(0.1));
        assert!(far(&out, &song(100)) <= 90);
    }

    #[test]
    fn letters_come_from_how_it_is_read() {
        let line = |words: &[&str]| Line {
            text: words.concat(),
            words: words.iter().map(|w| Word { text: (*w).into(), start_ms: 0, end_ms: 1 }).collect(),
            ..Default::default()
        };
        let said = |l: &Line, lang| -> Vec<String> {
            let name = |c: u8| LETTERS.as_bytes()[usize::from(c)] as char;
            spell(l, lang).into_iter().map(|w| w.into_iter().map(name).collect()).collect()
        };
        assert_eq!(said(&line(&["¡Qué ", "año, ", "don't!"]), Some("es")), ["que", "ano", "don't"]);
        let cat = said(&line(&["猫", "が", "いる"]), Some("ja"));
        assert_eq!((cat.concat().as_str(), cat[0].as_str()), ("nekogairu", "neko"));
    }

    #[test]
    fn what_is_cut_is_not_read() {
        assert!(Sounds::read(&[]).is_none() && Sounds::read(&[1, 0, 0, 0, 28, 0, 0, 0, 1]).is_none());
        // Más letras que instantes: se queda como estaba.
        let l = song(0);
        let mut data: Vec<u8> = [110i32, 28].iter().flat_map(|x| x.to_le_bytes()).collect();
        data.extend((0..110 * 28).flat_map(|_| (-3.3f32).to_le_bytes()));
        assert_eq!(refine(&l, &Sounds::read(&data).unwrap()).lines[1], l.lines[1]);
    }
}
