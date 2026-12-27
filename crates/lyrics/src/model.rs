use mp_core::text::{compose, is_han, scripts};
use serde::{Deserialize, Serialize};

/// Calidad de los tiempos, medida por nosotros. Lo que declare la fuente no cuenta:
/// LRCLIB marca como «por palabra» letras en las que cada línea es una sola pieza.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sync {
    /// Texto sin tiempos.
    #[default]
    None,
    Line,
    /// Varias piezas por línea, pero más grandes que una palabra. Lo habitual en japonés.
    Phrase,
    Word,
    Syllable,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Word {
    pub text: String,
    pub start_ms: u32,
    pub end_ms: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    #[serde(default)]
    pub start_ms: Option<u32>,
    #[serde(default)]
    pub end_ms: Option<u32>,
    pub text: String,
    /// Vacío si no hay tiempos dentro de la línea. Juntas, las piezas forman exactamente `text`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<Word>,
    /// Segundo texto con el mismo tiempo: suele ser una traducción que ya venía en el archivo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extra: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Lyrics {
    pub lines: Vec<Line>,
    pub sync: Sync,
    /// Código del idioma: `ja`, `ko`, `es`…, si se sabe.
    pub language: Option<String>,
    pub instrumental: bool,
}

/// Cuántas palabras tiene un texto. El japonés no separa: se cuentan los cambios de alfabeto y, dentro de
/// un tramo largo de kana, una palabra cada tres letras.
fn units(text: &str) -> usize {
    let s = scripts(text);
    if !(s.kana || (s.han && !s.hangul)) {
        return text.split_whitespace().filter(|w| w.chars().any(char::is_alphanumeric)).count();
    }
    let (mut n, mut run, mut last) = (0, 0, ' ');
    let class = |c: char| match c {
        _ if is_han(c) => 'h',
        _ if mp_core::text::is_katakana(c) => 'k',
        _ if mp_core::text::is_hiragana(c) => 'g',
        _ if c.is_alphanumeric() => 'a',
        _ => ' ',
    };
    for c in text.chars() {
        let k = class(c);
        if k != last || (k == 'g' && run >= 3) {
            // El hiragana detrás de un kanji suele ser su terminación, no otra palabra.
            n += (k != ' ' && !(k == 'g' && last == 'h')) as usize;
            run = 0;
        }
        run += 1;
        last = k;
    }
    n
}

impl Lyrics {
    /// Ordena, cierra los tiempos y mide la calidad. Se llama siempre tras leer cualquier formato.
    pub fn finish(mut self) -> Self {
        self.lines.iter_mut().for_each(|l| {
            l.text = compose(l.text.trim());
            l.words.iter_mut().for_each(|w| w.text = compose(&w.text));
            clean_words(l);
        });
        if self.lines.iter().any(|l| l.start_ms.is_some()) {
            // En una letra con tiempos, lo que no tiene ninguno son créditos o cabeceras.
            self.lines.retain(|l| l.start_ms.is_some());
            self.lines.sort_by_key(|l| l.start_ms);
        }
        for i in 0..self.lines.len() {
            let next = self.lines.get(i + 1).and_then(|n| n.start_ms);
            let l = &mut self.lines[i];
            let Some(start) = l.start_ms else { continue };
            l.end_ms = l.end_ms.filter(|e| *e > start).or(next.filter(|n| *n > start));
            if let (Some(e), Some(w)) = (l.end_ms, l.words.last_mut())
                && w.end_ms <= w.start_ms
            {
                w.end_ms = e.max(w.start_ms);
            }
        }
        self.sync = self.measure();
        if self.sync <= Sync::Line {
            self.lines.iter_mut().for_each(|l| l.words.clear());
        }
        if self.language.is_none() {
            self.language = self.guess_language();
        }
        self
    }

    fn measure(&self) -> Sync {
        let text = || self.lines.iter().filter(|l| !l.text.is_empty());
        if text().next().is_none() || !text().any(|l| l.start_ms.is_some()) {
            return Sync::None;
        }
        // Solo dicen algo las líneas que se podrían haber partido.
        let long: Vec<(&Line, usize)> = text().map(|l| (l, units(&l.text))).filter(|(_, u)| *u >= 2).collect();
        let split = long.iter().filter(|(l, _)| l.words.len() >= 2).count();
        if long.is_empty() || split * 2 < long.len() {
            return Sync::Line;
        }
        // Tiempos repartidos a partes iguales: alguien los ha calculado, no medido.
        let even = long.iter().filter(|(l, _)| l.words.len() >= 3 && evenly_spaced(&l.words)).count();
        let three = long.iter().filter(|(l, _)| l.words.len() >= 3).count();
        if three >= 5 && even * 10 >= three * 8 {
            return Sync::Line;
        }
        let pieces: usize = long.iter().map(|(l, _)| l.words.len().max(1)).sum();
        let units: usize = long.iter().map(|(_, u)| *u).sum();
        match pieces as f32 / units as f32 {
            r if r >= 1.6 => Sync::Syllable,
            r if r >= 0.7 => Sync::Word,
            _ => Sync::Phrase,
        }
    }

    pub fn guess_language(&self) -> Option<String> {
        let (mut kana, mut hangul, mut han, mut n) = (0, 0, 0, 0);
        for l in self.lines.iter().filter(|l| !l.text.is_empty()) {
            let s = scripts(&l.text);
            n += 1;
            kana += s.kana as usize;
            hangul += s.hangul as usize;
            han += (s.han && !s.kana) as usize;
        }
        // Muchas canciones mezclan estribillo en inglés: con una de cada cinco líneas basta.
        let enough = |x: usize| x * 5 >= n && x > 0;
        if enough(hangul) && hangul >= kana {
            Some("ko".into())
        } else if enough(kana) {
            Some("ja".into())
        } else if enough(han) {
            Some("zh".into())
        } else {
            None
        }
    }

    pub fn plain(&self) -> String {
        self.lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n")
    }

    /// Línea que toca en ese momento.
    pub fn line_at(&self, ms: u32) -> Option<usize> {
        let i = self.lines.partition_point(|l| l.start_ms.is_some_and(|s| s <= ms));
        i.checked_sub(1)
    }
}

/// Las piezas tienen que ir en orden y formar la línea; si no, no son de fiar y se quitan.
fn clean_words(l: &mut Line) {
    if l.words.is_empty() {
        return;
    }
    while l.words.last().is_some_and(|w| w.text.trim().is_empty()) {
        l.words.pop();
    }
    let flat = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
    let ordered = l.words.windows(2).all(|w| w[0].start_ms <= w[1].start_ms);
    if !ordered || flat(&l.words.iter().map(|w| w.text.as_str()).collect::<String>()) != flat(&l.text) {
        l.words.clear();
        return;
    }
    // Algunas fuentes se comen los espacios entre piezas: se recuperan de la línea.
    let mut rest = l.text.as_str();
    let n = l.words.len();
    for (i, w) in l.words.iter_mut().enumerate() {
        let mut want = w.text.chars().filter(|c| !c.is_whitespace()).count();
        let mut end = rest.len();
        for (at, c) in rest.char_indices() {
            if want == 0 && !c.is_whitespace() {
                end = at;
                break;
            }
            want -= (!c.is_whitespace()) as usize;
        }
        w.text = if i + 1 == n { rest.to_string() } else { rest[..end].to_string() };
        rest = &rest[end..];
    }
    for i in 0..n {
        let next = l.words.get(i + 1).map(|w| w.start_ms);
        let w = &mut l.words[i];
        if w.end_ms <= w.start_ms || next.is_some_and(|n| w.end_ms > n) {
            w.end_ms = next.unwrap_or(w.start_ms);
        }
    }
}

fn evenly_spaced(w: &[Word]) -> bool {
    let steps: Vec<f32> = w.windows(2).map(|p| (p[1].start_ms - p[0].start_ms) as f32).collect();
    let by_letter: Vec<f32> = w.windows(2).zip(&steps).map(|(p, s)| s / p[0].text.trim().chars().count().max(1) as f32).collect();
    let flat = |v: &[f32]| {
        let m = v.iter().sum::<f32>() / v.len() as f32;
        m > 0.0 && v.iter().all(|x| (x - m).abs() <= m * 0.03 + 1.0)
    };
    steps.len() >= 2 && (flat(&steps) || flat(&by_letter))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(start: u32, words: &[(&str, u32)]) -> Line {
        Line {
            start_ms: Some(start),
            text: words.iter().map(|w| w.0).collect(),
            words: words.iter().map(|w| Word { text: w.0.into(), start_ms: w.1, end_ms: 0 }).collect(),
            ..Default::default()
        }
    }
    fn of(lines: Vec<Line>) -> Lyrics {
        Lyrics { lines, ..Default::default() }.finish()
    }

    #[test]
    fn whole_line_as_one_word_is_line_sync() {
        // Lo que hace LRCLIB con «Lemon»: dice que hay palabras y no las hay.
        let l = of((0..10).map(|i| line(i * 4000, &[("これは一行だけの言葉です", i * 4000)])).collect());
        assert_eq!(l.sync, Sync::Line);
        assert!(l.lines[0].words.is_empty(), "no se finge precisión");
    }

    #[test]
    fn real_words() {
        let l = of((0..6)
            .map(|i| line(i * 4000, &[("uno ", i * 4000), ("dos ", i * 4000 + 310), ("tres", i * 4000 + 1200)]))
            .collect());
        assert_eq!(l.sync, Sync::Word);
        assert_eq!(l.lines[0].words[0].end_ms, 310);
        assert_eq!(l.lines[0].words[2].end_ms, 4000, "la última pieza acaba con la línea");
    }

    #[test]
    fn phrases() {
        let l =
            of((0..6).map(|i| line(i * 4000, &[("夜の街を歩いて", i * 4000), ("君に会いに行くよ", i * 4000 + 1700)])).collect());
        assert_eq!(l.sync, Sync::Phrase);
    }

    #[test]
    fn computed_times_are_not_word_sync() {
        let l = of((0..6)
            .map(|i| {
                line(
                    i * 4000,
                    &[("uno ", i * 4000), ("dos ", i * 4000 + 500), ("tres ", i * 4000 + 1000), ("cuatro", i * 4000 + 1500)],
                )
            })
            .collect());
        assert_eq!(l.sync, Sync::Line);
    }

    #[test]
    fn words_that_do_not_match_are_dropped_and_spaces_recovered() {
        let mut bad = line(0, &[("uno", 0), ("dos", 500)]);
        bad.text = "otra cosa".into();
        assert!(of(vec![bad]).lines[0].words.is_empty());

        let mut glued = line(0, &[("uno", 0), ("dos", 500)]);
        glued.text = "uno dos".into();
        clean_words(&mut glued);
        assert_eq!(glued.words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>(), ["uno ", "dos"]);
    }

    #[test]
    fn languages() {
        let l = |t: &[&str]| of(t.iter().map(|t| Line { text: (*t).into(), ..Default::default() }).collect()).language;
        assert_eq!(l(&["안녕", "hello", "baby", "oh"]).as_deref(), Some("ko"));
        assert_eq!(l(&["さくら", "東京"]).as_deref(), Some("ja"));
        assert_eq!(l(&["我爱你", "月亮"]).as_deref(), Some("zh"));
        assert_eq!(l(&["hola"]), None);
    }

    #[test]
    fn split_marks_are_joined() {
        // Caso real en LRCLIB: «が» llega como «か» + U+3099.
        let l = of(vec![line(0, &[("き\u{304b}\u{3099}", 0), ("する", 400)])]);
        assert_eq!(l.lines[0].text, "きがする");
    }

    #[test]
    fn current_line() {
        let l = of(vec![line(1000, &[("a", 1000)]), line(3000, &[("b", 3000)])]);
        assert_eq!((l.line_at(0), l.line_at(1000), l.line_at(2999), l.line_at(9000)), (None, Some(0), Some(0), Some(1)));
    }
}
