//! Pone cada palabra en su sitio a partir de lo que ha oído `fastify-oido` (carpeta `oido`).
//! El oído da, para cada trozo de la letra, cuánto casa con cada instante; aquí se busca el recorrido que mejor casa
//! sin desordenar la letra ni alejarse de los tiempos de cada línea.
//! Con las letras por líneas de LRCLIB tal cual y 14 canciones de tiempos medidos por personas, la mitad de las
//! palabras cae a menos de 0,065 s de la suya; con el cálculo de `pace`, a 0,28.

use crate::{Line, Lyrics, Sync, Word, pace::pieces};
use std::{collections::BTreeMap, fmt::Write};

/// Milisegundos de cada instante.
const FRAME: f32 = 20.0;
/// Tramos cortos: acierta lo mismo que con los 30 s de Whisper y gasta la mitad de memoria.
const WINDOW: u32 = 12_500;
const MARGIN: u32 = 500;
/// Tramos con los que se tantea cuánto va corrida.
const SOME: usize = 5;
/// Una línea que dura más es una línea y después música.
const LONGEST: u32 = 10_500;
/// Lo que se busca alrededor de cada línea, y lo que puede ir corrida la letra entera sin volver a escucharla.
const FAR: f32 = 1_000.0;
const NEAR: f32 = 300.0;
/// Dónde más se busca si no se reconoce en su sitio.
const ELSEWHERE: [f32; 6] = [1_800.0, -1_800.0, 3_600.0, -3_600.0, 5_400.0, -5_400.0];
/// Atiende a cada palabra un poco después de que empiece.
const LATE: f32 = 70.0;
/// Cuánto destaca el instante de cada trozo sobre los demás, y cuántos van en orden. Con la letra de otra canción,
/// como mucho 3,2 y 0,52, casi nunca a la vez; con la suya, desde 3,8 y 0,64.
const SHARP: f32 = 2.8;
const ORDER: f32 = 0.57;
/// Una sílaba cantada no se alarga más.
const SYLLABLE: f32 = 450.0;
/// Lo que puntúa un instante sin letra: lo que destaque menos que esto es silencio o la voz de otra línea.
const HUSH: f32 = 1.7;
/// Lo que cuesta empezar una línea a 0,1 s de donde dice la letra: van puestas a ojo y fallan hasta 0,7 s.
const PULL: f32 = 8.0;
/// Lo que suma empezar una línea, u otra palabra, justo donde arranca la voz.
const ATTACK: (f32, f32) = (10.0, 3.0);
const NEVER: f32 = -1e6;
const STAY: u8 = 0;
const STEP: u8 = 1;
const CALM: u8 = 2;

/// La letra con el tiempo de cada palabra, escuchando con `ear`: recibe lo que hay que oír y devuelve lo oído.
/// `lag`: lo que se cree que va corrida, en ms. `early` se llama en cuanto se sabe cuánto va corrida de verdad, mucho
/// antes de acabar.
/// `None` si no se ha podido oír o la letra no es la de esa canción: entonces vale más no tocarla.
pub fn listen(l: &Lyrics, lag: f32, ear: &mut dyn FnMut(&str) -> Option<Vec<u8>>, early: &mut dyn FnMut(f32)) -> Option<Lyrics> {
    let mut hear = |lag: f32, few: bool| read(&ear(&plan(l, lag, few)?)?, l.lines.len());
    // Con unos pocos tramos se sabe cuánto va corrida, sin oírla entera dos veces. Si ahí no se reconoce, puede ser de
    // otra copia de la canción, con más o menos entrada.
    let (mut lag, mut at) = (lag, lag);
    let mut elsewhere = ELSEWHERE.into_iter();
    for _ in 0..ELSEWHERE.len() + 3 {
        let some = hear(at, true)?;
        match belongs(&some).then(|| drift(l, &some, at)).flatten() {
            Some(more) => {
                lag = at;
                if more.abs() < NEAR {
                    early(at + more);
                    break;
                }
                at += more;
                lag = at;
            }
            None => match elsewhere.next() {
                Some(far) => at = lag + far,
                // Ni aquí ni allá: no es la suya, y oírla entera sería gastar para nada.
                None => return None,
            },
        }
    }
    for _ in 0..2 {
        let heard = hear(lag, false)?;
        let more = belongs(&heard).then(|| drift(l, &heard, lag)).flatten()?;
        lag += more;
        if more.abs() < NEAR {
            return Some(align(l, &heard, lag));
        }
    }
    None
}

/// Lo que se le pasa al oído por la entrada, con la letra corrida `lag` ms: todo o unos pocos tramos. `None`: no hay nada que escuchar.
fn plan(l: &Lyrics, lag: f32, few: bool) -> Option<String> {
    let mut all: Vec<(u32, u32, Vec<usize>)> = Vec::new();
    for (i, x) in l.lines.iter().enumerate() {
        let Some((s, e)) = span(x) else { continue };
        let (a, b) = (s.saturating_sub(MARGIN), e.min(s + LONGEST) + MARGIN);
        match all.last_mut() {
            Some(w) if b <= w.0 + WINDOW && a <= w.1 + 3_000 => {
                w.1 = w.1.max(b);
                w.2.push(i);
            }
            // La primera palabra de un tramo se lleva también la voz que venía de antes: se vuelve a oír la última
            // línea del anterior, y así solo le pasa a ella.
            last => {
                let before = last.and_then(|w| w.2.last().copied()).and_then(|k| Some((k, span(&l.lines[k])?)));
                match before.filter(|(_, (p, q))| *q + 1_000 >= s && b <= p.saturating_sub(MARGIN) + WINDOW) {
                    Some((k, (p, _))) => all.push((p.saturating_sub(MARGIN), b, vec![k, i])),
                    None => all.push((a, b, vec![i])),
                }
            }
        }
    }
    if few && all.len() > SOME {
        let n = all.len();
        let mut i = 0;
        all.retain(|_| {
            i += 1;
            // Repartidos por toda la canción.
            i * SOME / n > (i - 1) * SOME / n
        });
    }
    let mut out = String::new();
    let there = |ms: u32| (ms as f32 + lag).max(0.0) as u32;
    for (a, b, lines) in all {
        let _ = writeln!(out, "W {} {}", there(a), there(b));
        for i in lines {
            let _ = writeln!(out, "L {i} {}", l.lines[i].text.replace(['\n', '\r'], " "));
        }
    }
    Some(out).filter(|x| !x.is_empty())
}

fn span(x: &Line) -> Option<(u32, u32)> {
    let (s, e) = (x.start_ms?, x.end_ms?);
    (e > s && x.text.chars().any(char::is_alphanumeric)).then_some((s, e))
}

/// Un tramo oído.
struct Heard {
    from: f32,
    pieces: Vec<Piece>,
    frames: usize,
    /// Trozos × instantes.
    score: Vec<f32>,
    /// Cuánto arranca la voz en cada instante, comparado con el resto del tramo.
    rise: Vec<f32>,
}

struct Piece {
    line: usize,
    at: usize,
}

/// Lee la salida del oído. `None` si está cortada o no es para esta letra.
fn read(data: &[u8], lines: usize) -> Option<Vec<Heard>> {
    let mut rest = data.as_chunks::<4>().0.iter().copied();
    let mut out = Vec::new();
    while let Some(from) = rest.next() {
        let mut int = || rest.next().map(i32::from_le_bytes);
        let (n, frames) = (usize::try_from(int()?).ok()?, usize::try_from(int()?).ok()?);
        if n == 0 || n > 512 || frames == 0 || frames > 1500 {
            return None;
        }
        let mut pieces = Vec::with_capacity(n);
        for _ in 0..n {
            let (line, at) = (usize::try_from(int()?).ok()?, usize::try_from(int()?).ok()?);
            int()?;
            int()?;
            pieces.push(Piece { line, at });
        }
        let score: Vec<f32> = rest.by_ref().take(n * frames).map(f32::from_le_bytes).collect();
        let mut rise: Vec<f32> = rest.by_ref().take(frames).map(f32::from_le_bytes).collect();
        level(&mut rise);
        let sane = rise.len() == frames && score.len() == n * frames && score.iter().all(|x| x.is_finite());
        if !sane || pieces.iter().any(|p| p.line >= lines) || !pieces.is_sorted_by_key(|p| (p.line, p.at)) {
            return None;
        }
        out.push(Heard { from: i32::from_le_bytes(from) as f32, pieces, frames, score, rise });
    }
    Some(out)
}

/// Cada valor, en desviaciones respecto a los demás.
fn level(v: &mut [f32]) {
    let n = v.len().max(1) as f32;
    let mean = v.iter().sum::<f32>() / n;
    let dev = (v.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / n).sqrt() + 1e-6;
    v.iter_mut().for_each(|x| *x = ((*x - mean) / dev).clamp(-1.0, 3.0));
}

/// Cuánto más va corrida la letra, además de `lag`. La primera línea de cada tramo no lo dice bien.
fn drift(l: &Lyrics, heard: &[Heard], lag: f32) -> Option<f32> {
    let (mut inner, mut all) = (Vec::new(), Vec::new());
    for h in heard {
        for (p, t) in h.pieces.iter().zip(path(h, l, FAR, lag + LATE, 0.0)).filter(|(p, _)| p.at == 0) {
            let Some((t, s)) = t.zip(l.lines[p.line].start_ms) else { continue };
            all.push(t - LATE - lag - s as f32);
            if p.line != h.pieces[0].line {
                inner.push(t - LATE - lag - s as f32);
            }
        }
    }
    median(if inner.len() >= 5 { &mut inner } else { &mut all })
}

/// La misma letra con cada palabra donde se ha oído.
fn align(l: &Lyrics, heard: &[Heard], lag: f32) -> Lyrics {
    let shift = lag + LATE;
    let mut time: BTreeMap<(usize, usize), f32> = BTreeMap::new();
    for h in heard {
        for (p, t) in h.pieces.iter().zip(path(h, l, FAR, shift, PULL)) {
            if let Some(t) = t {
                time.entry((p.line, p.at)).or_insert(t);
            }
        }
    }

    let mut out = l.clone();
    let mut last = 0.0f32;
    for (i, line) in out.lines.iter_mut().enumerate() {
        let cut = pieces(&line.text, l.language.as_deref());
        let Some((start, end)) = span(line) else {
            line.words.clear();
            if let Some(s) = line.start_ms {
                line.start_ms = Some((s as f32 + lag).max(last) as u32);
            }
            continue;
        };
        let end = (end as f32 + lag).max(last + 1.0);
        let mut at = 0;
        let mut words: Vec<Word> = Vec::with_capacity(cut.len());
        let (mut syllables, mut before) = (0, 0);
        for (text, n) in cut {
            // El trozo que cubre el principio de la palabra.
            let t = time.range((i, 0)..=(i, at)).next_back().map_or(start as f32 + shift, |x| *x.1) - LATE;
            let t = t.max(last).max(words.last().map_or(0.0, |w| w.start_ms as f32));
            if let Some(w) = words.last_mut() {
                // Tras un silencio dentro de la línea, la palabra de antes ya había acabado.
                w.end_ms = t.min(w.start_ms as f32 + SYLLABLE * (before + 1) as f32) as u32;
            }
            before = n;
            at += text.len();
            syllables += n;
            words.push(Word { text, start_ms: t as u32, end_ms: t as u32 });
        }
        // La última acaba al ritmo de las demás, no cuando empieza la línea siguiente.
        if let (Some(first), Some(n)) = (words.first().map(|w| w.start_ms as f32), words.len().checked_sub(1)) {
            let w = &mut words[n];
            let each = if n > 0 { (w.start_ms as f32 - first) / syllables.max(2) as f32 } else { 250.0 };
            let long = (each.clamp(80.0, 500.0) * 2.5).max(250.0);
            w.end_ms = (w.start_ms as f32 + long).min(end.max(w.start_ms as f32 + 120.0)) as u32;
            line.start_ms = Some(first as u32);
            last = w.end_ms as f32;
        }
        line.words = words;
    }
    // Los silencios no se meten en la línea que viene.
    for i in (1..out.lines.len()).rev() {
        let next = out.lines[i].start_ms;
        let x = &mut out.lines[i - 1];
        if x.words.is_empty() && next.is_some() {
            x.start_ms = x.start_ms.min(next);
        }
    }
    // Cada línea acaba donde empieza la siguiente, como en las letras que solo traen líneas.
    for i in 0..out.lines.len() {
        let next = out.lines.get(i + 1).and_then(|n| n.start_ms);
        let x = &mut out.lines[i];
        x.end_ms = next.filter(|n| Some(*n) > x.start_ms).or(x.words.last().map(|w| w.end_ms)).or(x.end_ms);
    }
    out.sync = Sync::Word;
    out
}

/// ¿Es la letra de lo que suena?
fn belongs(heard: &[Heard]) -> bool {
    let (mut tops, mut pairs, mut good) = (Vec::new(), 0u32, 0u32);
    for h in heard {
        let mut before: Option<usize> = None;
        for row in h.score.chunks_exact(h.frames) {
            let Some((at, top)) = row.iter().copied().enumerate().max_by(|a, b| a.1.total_cmp(&b.1)) else { continue };
            tops.push(top);
            if let Some(b) = before.replace(at) {
                pairs += 1;
                good += u32::from(at >= b && at - b < 60);
            }
        }
    }
    median(&mut tops).is_some_and(|m| m > SHARP) && f64::from(good) >= f64::from(ORDER) * f64::from(pairs)
}

fn median(v: &mut [f32]) -> Option<f32> {
    let n = v.len();
    (n > 0).then(|| *v.select_nth_unstable_by(n / 2, f32::total_cmp).1)
}

/// Cuándo empieza cada trozo, en ms: el recorrido en orden que más casa.
fn path(h: &Heard, l: &Lyrics, far: f32, shift: f32, pull: f32) -> Vec<Option<f32>> {
    let (n, fr) = (h.pieces.len(), h.frames);
    let ms = |t: usize| h.from + t as f32 * FRAME;
    // Los instantes en los que puede sonar cada trozo.
    let room = |i: usize| {
        let x = &l.lines[h.pieces[i].line];
        let (s, e) = span(x).unwrap_or((0, 0));
        (s as f32 + shift - far, e as f32 + shift + far)
    };
    // De dónde se llega a cada casilla: se sigue en el trozo, se viene del anterior o de un silencio.
    let mut best = vec![NEVER; n * fr];
    let mut from = vec![STAY; n * fr];
    // Silencio antes de cada palabra, y desde qué instante dura.
    let mut calm = vec![(NEVER, 0usize); n * fr];
    for i in 0..n {
        let (lo, hi) = room(i);
        let p = &h.pieces[i];
        // Delante de cada palabra puede haber silencio; dentro de una, no.
        let opens = i == 0 || h.pieces[i - 1].line != p.line || l.lines[p.line].text.as_bytes().get(p.at) == Some(&b' ');
        for t in 0..fr {
            let prev = |v: &[f32], k: usize| if t > 0 { v[k * fr + t - 1] } else { NEVER };
            let step = if i > 0 {
                prev(&best, i - 1)
            } else if t == 0 {
                0.0
            } else {
                NEVER
            };
            let quiet = if opens && t > 0 { calm[i * fr + t - 1].0 } else { NEVER };
            if opens {
                let since = if t > 0 { calm[i * fr + t - 1].1 } else { 0 };
                calm[i * fr + t] = if step > quiet { (step + HUSH, t) } else { (quiet.max(NEVER) + HUSH, since) };
            }
            if !(lo..=hi).contains(&ms(t)) {
                continue;
            }
            let stay = prev(&best, i);
            // Cuesta alejarse de donde dice la letra que empieza la línea.
            let toll = if p.at == 0 && pull > 0.0 { pull * ((ms(t) - lo - far) / 100.0).abs() } else { 0.0 };
            // Mejor si ahí arranca la voz. El oído va LATE por detrás de ella.
            let rise = if opens {
                h.rise.get((t + 1).wrapping_sub((LATE / FRAME).round() as usize)).copied().unwrap_or(0.0)
            } else {
                0.0
            };
            let toll = toll - rise * if p.at == 0 { ATTACK.0 } else { ATTACK.1 };
            let (step, quiet) = (step - toll, quiet - toll);
            let top = stay.max(step).max(quiet);
            if top > NEVER / 2.0 {
                best[i * fr + t] = top + h.score[i * fr + t];
                from[i * fr + t] = if top == step {
                    STEP
                } else if top == quiet {
                    CALM
                } else {
                    STAY
                };
            }
        }
    }
    let mut out = vec![None; n];
    let end = |t: usize| best[(n - 1) * fr + t] + HUSH * (fr - 1 - t) as f32;
    let Some(mut t) = (0..fr).filter(|t| best[(n - 1) * fr + t] > NEVER / 2.0).max_by(|a, b| end(*a).total_cmp(&end(*b))) else {
        return out;
    };
    for i in (0..n).rev() {
        while from[i * fr + t] == STAY && t > 0 {
            t -= 1;
        }
        out[i] = Some(ms(t));
        if t == 0 {
            break;
        }
        t = if from[i * fr + t] == CALM { calm[i * fr + t - 1].1 } else { t };
        if t == 0 {
            break;
        }
        t -= 1;
    }
    out
}

/// Lo que van corridos los tiempos por palabra de una letra respecto a los oídos, y cuánto se separan sin contar eso.
/// Muchas letras traen tiempos «por palabra» que alguien calculó: se separan más de 0,125 s; las medidas, unos 0,07.
pub fn disagreement(theirs: &Lyrics, ours: &Lyrics) -> Option<(f32, f32)> {
    let mut d = Vec::new();
    for (a, b) in theirs.lines.iter().zip(&ours.lines) {
        let mut at = 0;
        let starts: BTreeMap<usize, u32> = b
            .words
            .iter()
            .map(|w| {
                let k = at;
                at += w.text.len();
                (k, w.start_ms)
            })
            .collect();
        let mut at = 0;
        for w in &a.words {
            if at > 0
                && let Some(t) = starts.get(&at)
            {
                d.push(*t as f32 - w.start_ms as f32);
            }
            at += w.text.len();
        }
    }
    let m = median(&mut d).filter(|_| d.len() >= 20)?;
    d.iter_mut().for_each(|x| *x = (*x - m).abs());
    Some((m, median(&mut d)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Letra inventada: diez líneas de cuatro palabras, una cada 3 s.
    fn song() -> Lyrics {
        let lines = (0..10).map(|i| Line {
            start_ms: Some(2_000 + i * 3_000),
            end_ms: Some(5_000 + i * 3_000),
            text: "uno dos tres cuatro".into(),
            ..Default::default()
        });
        Lyrics { lines: lines.collect(), ..Default::default() }.finish()
    }
    /// Cuándo se canta de verdad cada palabra: nada que ver con repartirla por sílabas.
    const SUNG: [u32; 4] = [100, 300, 1_440, 1_900];

    /// Un oído de mentira: en cada instante atiende a la palabra que suena, si está en lo que le han pasado.
    fn ear(real: impl Fn(usize, usize) -> u32) -> impl FnMut(&str) -> Option<Vec<u8>> {
        move |plan| {
            let mut out = Vec::new();
            for w in plan.split("W ").filter(|x| !x.is_empty()) {
                let mut rows = w.lines();
                let (from, to) = rows.next()?.split_once(' ')?;
                let (from, to): (u32, u32) = (from.parse().ok()?, to.parse().ok()?);
                let frames = (to - from) / 20;
                let mut pieces = Vec::new();
                for r in rows {
                    let (line, text) = r.strip_prefix("L ")?.split_once(' ')?;
                    let mut at = 0;
                    for (k, word) in text.split(' ').enumerate() {
                        pieces.push((line.parse::<usize>().ok()?, k, at - usize::from(k > 0), at + word.len()));
                        at += word.len() + usize::from(k < 9);
                    }
                }
                for x in [from, pieces.len() as u32, frames] {
                    out.extend((x as i32).to_le_bytes());
                }
                for (line, _, a, b) in &pieces {
                    for x in [*line as i32, *a as i32, *b as i32, 0] {
                        out.extend(x.to_le_bytes());
                    }
                }
                for (line, k, ..) in &pieces {
                    let start = real(*line, *k) + LATE as u32;
                    for t in 0..frames {
                        let now = from + t * 20;
                        let on = now + 10 >= start && now + 10 < start + 200;
                        out.extend(if on { 4.0f32 } else { 0.0 }.to_le_bytes());
                    }
                }
                out.extend((0..frames).flat_map(|_| 0.0f32.to_le_bytes()));
            }
            Some(out)
        }
    }
    fn far(l: &Lyrics, real: impl Fn(usize, usize) -> u32) -> i64 {
        let each = l.lines.iter().enumerate().flat_map(|(i, x)| x.words.iter().enumerate().map(move |(k, w)| (i, k, w.start_ms)));
        each.map(|(i, k, t)| (i64::from(t) - i64::from(real(i, k))).abs()).max().unwrap()
    }

    #[test]
    fn every_word_lands_where_it_is_sung() {
        let l = song();
        let real = |i: usize, k: usize| 2_000 + i as u32 * 3_000 + SUNG[k];
        let out = listen(&l, 0.0, &mut ear(real), &mut |_| {}).unwrap();
        assert_eq!(out.sync, Sync::Word);
        assert!(far(&out, real) <= 40, "{:?}", out.lines[3]);
        for x in &out.lines {
            assert_eq!(x.words.iter().map(|w| w.text.as_str()).collect::<String>(), x.text);
            assert!(x.words.windows(2).all(|w| w[0].end_ms <= w[1].start_ms));
        }
        // La pausa larga antes de «tres» no alarga «dos».
        assert!(out.lines[0].words[1].end_ms < out.lines[0].words[2].start_ms);
        assert!(disagreement(&out, &l).is_none() && disagreement(&out, &out) == Some((0.0, 0.0)));
    }

    #[test]
    fn a_letter_that_runs_late_is_put_back() {
        for late in [-700i32, 800, 1_100, -2_300, -4_200] {
            let l = song();
            let real = |i: usize, k: usize| (2_000 + i as i32 * 3_000 + SUNG[k] as i32 - late).max(0) as u32;
            let mut rounds = 0;
            let mut e = ear(real);
            let mut early = None;
            let mut hear = |p: &str| {
                rounds += 1;
                e(p)
            };
            let out = listen(&l, 0.0, &mut hear, &mut |lag| early = Some(lag));
            assert!(far(&out.unwrap(), real) <= 60, "{late}");
            assert!((3..=8).contains(&rounds), "{late}: {rounds} vueltas");
            // Cuánto va corrida se sabe antes de acabar.
            assert!((early.unwrap() + late as f32 - 100.0).abs() <= 60.0, "{late}: {early:?}");
            // Si el usuario ya la había corrido, se acierta a la primera.
            let mut e = ear(real);
            let mut rounds = 0;
            let mut hear = |p: &str| {
                rounds += 1;
                e(p)
            };
            let out = listen(&l, -late as f32, &mut hear, &mut |_| {});
            assert!(far(&out.unwrap(), real) <= 60 && rounds == 2);
        }
    }

    #[test]
    fn what_is_not_heard_changes_nothing() {
        let l = song();
        let listen = |l: &Lyrics, lag: f32, ear: &mut dyn FnMut(&str) -> Option<Vec<u8>>| super::listen(l, lag, ear, &mut |_| {});
        assert!(listen(&l, 0.0, &mut |_| None).is_none(), "el oído ha fallado");
        assert!(listen(&l, 0.0, &mut |_| Some(vec![1, 2, 3, 4, 5, 6, 7, 8])).is_none(), "salida cortada");
        assert!(listen(&l, 0.0, &mut ear(|i, k| ((i * 7 + k * 3) % 10) as u32 * 3_000)).is_none(), "otra letra");
        let bare =
            Lyrics { lines: vec![Line { text: "sin tiempos".into(), ..Default::default() }], ..Default::default() }.finish();
        assert!(listen(&bare, 0.0, &mut |_| panic!("no hay nada que escuchar")).is_none());
    }
}
