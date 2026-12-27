//! Lectura de japonés con Lindera e IPADIC, más las reglas que hacen falta en canciones.

use crate::reading::{Piece, Ruby};
use lindera::{dictionary::load_dictionary, mode::Mode, segmenter::Segmenter};
use mp_core::text::{is_han, is_hiragana, is_katakana};
use std::{borrow::Cow, sync::OnceLock};

fn segmenter() -> Option<&'static Segmenter> {
    static S: OnceLock<Option<Segmenter>> = OnceLock::new();
    S.get_or_init(|| Some(Segmenter::new(Mode::Normal, load_dictionary("embedded://ipadic").ok()?, None))).as_ref()
}

struct Token {
    text: String,
    pos: String,
    sub: String,
    /// En hiragana.
    kana: Option<String>,
    /// Cómo se pronuncia: solo se usa para は, へ y saludos.
    said: Option<String>,
}

pub fn read(text: &str) -> Vec<Piece> {
    let Some(mut tokens) = tokenize(text) else {
        return vec![Piece { text: text.into(), latin: String::new(), ruby: Vec::new(), corrected: false }];
    };
    fix_common(&mut tokens);
    let mut out: Vec<(Piece, String)> = Vec::new();
    let mut open = false; // la palabra anterior admite terminaciones
    let mut prev_verbal = false;
    for t in tokens {
        let word = t.text.chars().any(char::is_alphanumeric);
        let kana = spoken(&t);
        let verbal = matches!(t.pos.as_str(), "動詞" | "形容詞" | "助動詞");
        let tail = match (t.pos.as_str(), t.sub.as_str()) {
            // «desu» y «da» se escriben aparte; el «da» de pasado («sakenda») no.
            ("助動詞", "特殊・デス" | "特殊・ダ") => false,
            ("助動詞", _) => prev_verbal,
            ("動詞", "接尾" | "非自立") => prev_verbal,
            ("助詞", "接続助詞") => {
                prev_verbal && matches!(t.text.as_str(), "て" | "で" | "ば" | "ちゃ" | "じゃ" | "たり" | "だり")
            }
            ("形容詞", "接尾" | "非自立") => prev_verbal,
            ("名詞", "接尾") => true,
            _ => false,
        };
        // «行っ» + «た»: la っ necesita la consonante siguiente.
        let doubled = out.last().is_some_and(|(_, k)| k.ends_with('っ'));
        let ruby = ruby(&t);
        if word && open && (tail || doubled) {
            let (p, k) = out.last_mut().expect("hay palabra abierta");
            p.text.push_str(&t.text);
            p.ruby.extend(ruby);
            k.push_str(&kana);
        } else {
            out.push((
                Piece { text: t.text.clone(), latin: String::new(), ruby, corrected: false },
                if word { kana } else { String::new() },
            ));
        }
        open = word;
        prev_verbal = word && (verbal || (tail && prev_verbal));
    }
    out.into_iter()
        .map(|(mut p, k)| {
            p.latin = to_latin(&k);
            if p.ruby.iter().all(|r| r.reading.is_none()) {
                p.ruby.clear();
            }
            p
        })
        .collect()
}

fn tokenize(text: &str) -> Option<Vec<Token>> {
    let mut raw = segmenter()?.segment(Cow::Borrowed(text)).ok()?;
    let mut out = Vec::with_capacity(raw.len());
    let mut at = 0;
    for t in raw.iter_mut() {
        let surface = t.surface.to_string();
        // El analizador puede saltarse espacios: se reponen para no perder ni una letra.
        let found = text[at..].find(surface.as_str())? + at;
        if found > at {
            out.push(blank(&text[at..found]));
        }
        at = found + surface.len();
        let d = t.details();
        let get = |i: usize| d.get(i).filter(|s| **s != "*" && !s.is_empty()).map(|s| s.to_string());
        let own = surface.chars().all(|c| is_hiragana(c) || is_katakana(c));
        out.push(Token {
            pos: get(0).unwrap_or_default(),
            // En los auxiliares importa el tipo de conjugación, no la subcategoría.
            sub: get(if d.first().is_some_and(|p| *p == "助動詞") { 4 } else { 1 }).unwrap_or_default(),
            kana: if own { Some(hiragana(&surface)) } else { get(7).map(|s| hiragana(&s)) },
            said: get(8).map(|s| hiragana(&s)),
            text: surface,
        });
    }
    if at < text.len() {
        out.push(blank(&text[at..]));
    }
    Some(out)
}

fn blank(s: &str) -> Token {
    Token { text: s.into(), pos: "記号".into(), sub: "空白".into(), kana: None, said: None }
}

/// Lecturas en las que el diccionario falla casi siempre en canciones.
fn fix_common(t: &mut Vec<Token>) {
    let mut i = 0;
    while i < t.len() {
        let prev_noun = i > 0 && t[i - 1].pos == "名詞";
        let next = t.get(i + 1).map(|n| n.text.clone()).unwrap_or_default();
        let set = |t: &mut Token, k: &str| t.kana = Some(k.into());
        match t[i].text.as_str() {
            // «kun» solo detrás de un nombre: «太郎君».
            "君" if !prev_noun => {
                set(&mut t[i], "きみ");
                t[i].sub = "代名詞".into();
            }
            "一" | "二" if next == "人" => {
                let k = if t[i].text == "一" { "ひとり" } else { "ふたり" };
                t.remove(i + 1);
                t[i].text.push('人');
                t[i].pos = "名詞".into();
                t[i].sub = "一般".into();
                set(&mut t[i], k);
            }
            "何" => {
                let nan = [
                    "だ",
                    "で",
                    "です",
                    "の",
                    "て",
                    "と",
                    "なら",
                    "だろ",
                    "だろう",
                    "でしょう",
                    "度",
                    "回",
                    "年",
                    "人",
                    "時",
                    "なの",
                ];
                set(&mut t[i], if nan.contains(&next.as_str()) { "なん" } else { "なに" });
            }
            "日" if !prev_noun && t[i].kana.as_deref() != Some("ひ") => {
                set(&mut t[i], "ひ");
                t[i].sub = "一般".into();
            }
            "明日" => set(&mut t[i], "あした"),
            "私" => set(&mut t[i], "わたし"),
            "家" if !prev_noun => set(&mut t[i], "いえ"),
            "他" => set(&mut t[i], "ほか"),
            "側" if !prev_noun => set(&mut t[i], "そば"),
            _ => {}
        }
        i += 1;
    }
}

fn spoken(t: &Token) -> String {
    let Some(k) = &t.kana else {
        return t.text.clone();
    };
    match &t.said {
        Some(s) if t.pos == "助詞" && matches!(t.text.as_str(), "は" | "へ" | "には" | "では" | "とは") => s.clone(),
        Some(s) if t.pos == "感動詞" && k.ends_with('は') && s.ends_with('わ') => format!("{}わ", k.trim_end_matches('は')),
        _ => k.clone(),
    }
}

pub fn hiragana(s: &str) -> String {
    s.chars().map(|c| if matches!(c, 'ァ'..='ヶ') { char::from_u32(c as u32 - 0x60).unwrap_or(c) } else { c }).collect()
}

/// Pone la lectura solo sobre los kanji: «食べる» da 食(た)べる.
fn ruby(t: &Token) -> Vec<Ruby> {
    let plain = || vec![Ruby { base: t.text.clone(), reading: None }];
    let Some(kana) = &t.kana else { return plain() };
    if !t.text.chars().any(|c| is_han(c) || c.is_ascii_digit()) {
        return plain();
    }
    // Tramos alternos de kana y de lo demás.
    let mut runs: Vec<(bool, String)> = Vec::new();
    for c in t.text.chars() {
        let k = (is_hiragana(c) || is_katakana(c)) && !matches!(c, 'ヶ' | 'ヵ');
        match runs.last_mut() {
            Some((x, s)) if *x == k => s.push(c),
            _ => runs.push((k, c.to_string())),
        }
    }
    let chars: Vec<char> = kana.chars().collect();
    let mut out = Vec::new();
    if fit(&runs, &chars, &mut out) { out } else { vec![Ruby { base: t.text.clone(), reading: Some(kana.clone()) }] }
}

/// Reparte la lectura entre los tramos, probando los cortes posibles.
fn fit(runs: &[(bool, String)], kana: &[char], out: &mut Vec<Ruby>) -> bool {
    let Some(((is_kana, base), rest)) = runs.split_first() else { return kana.is_empty() };
    if *is_kana {
        let want: Vec<char> = hiragana(base).chars().collect();
        if !kana.starts_with(&want) {
            return false;
        }
        out.push(Ruby { base: base.clone(), reading: None });
        if fit(rest, &kana[want.len()..], out) {
            return true;
        }
        out.pop();
        return false;
    }
    // Cada kanji lee al menos una kana.
    let min = if rest.is_empty() { kana.len() } else { base.chars().count().min(kana.len()) };
    for n in min.max(1)..=kana.len() {
        out.push(Ruby { base: base.clone(), reading: Some(kana[..n].iter().collect()) });
        if fit(rest, &kana[n..], out) {
            return true;
        }
        out.pop();
    }
    false
}

/// Hepburn sin marcas de vocal larga, como se escribe en las letras: «toukyou», «tawaa».
pub fn to_latin(kana: &str) -> String {
    let c: Vec<char> = hiragana(kana).chars().collect();
    let mut out = String::new();
    let (mut i, mut double) = (0, false);
    while i < c.len() {
        let small = c.get(i + 1).copied().and_then(|n| pair(c[i], n));
        let syl: Cow<'static, str> = match small {
            Some(s) => {
                i += 1;
                s.into()
            }
            None => match c[i] {
                'っ' => {
                    double = true;
                    i += 1;
                    continue;
                }
                'ー' => {
                    if let Some(v) = out.chars().last().filter(|v| "aeiou".contains(*v)) {
                        out.push(v);
                    }
                    i += 1;
                    continue;
                }
                'ん' => {
                    let vowel = c.get(i + 1).is_some_and(|n| "あいうえおやゆよ".contains(*n));
                    if vowel { "n'".into() } else { "n".into() }
                }
                x => match single(x) {
                    Some(s) => s.into(),
                    None => x.to_string().into(),
                },
            },
        };
        if double {
            if syl.starts_with("ch") {
                out.push('t');
            } else if let Some(f) = syl.chars().next().filter(|f| f.is_ascii_alphabetic() && !"aeioun".contains(*f)) {
                out.push(f);
            }
            double = false;
        }
        out.push_str(&syl);
        i += 1;
    }
    out
}

fn single(c: char) -> Option<&'static str> {
    const T: &[(&str, [&str; 5])] = &[
        ("あいうえお", ["a", "i", "u", "e", "o"]),
        ("かきくけこ", ["ka", "ki", "ku", "ke", "ko"]),
        ("がぎぐげご", ["ga", "gi", "gu", "ge", "go"]),
        ("さしすせそ", ["sa", "shi", "su", "se", "so"]),
        ("ざじずぜぞ", ["za", "ji", "zu", "ze", "zo"]),
        ("たちつてと", ["ta", "chi", "tsu", "te", "to"]),
        ("だぢづでど", ["da", "ji", "zu", "de", "do"]),
        ("なにぬねの", ["na", "ni", "nu", "ne", "no"]),
        ("はひふへほ", ["ha", "hi", "fu", "he", "ho"]),
        ("ばびぶべぼ", ["ba", "bi", "bu", "be", "bo"]),
        ("ぱぴぷぺぽ", ["pa", "pi", "pu", "pe", "po"]),
        ("まみむめも", ["ma", "mi", "mu", "me", "mo"]),
        ("らりるれろ", ["ra", "ri", "ru", "re", "ro"]),
        ("やゆよわを", ["ya", "yu", "yo", "wa", "o"]),
        ("ぁぃぅぇぉ", ["a", "i", "u", "e", "o"]),
        ("ゃゅょゎゔ", ["ya", "yu", "yo", "wa", "vu"]),
        ("ゐゑゕゖ・", ["i", "e", "ka", "ke", " "]),
    ];
    T.iter().find_map(|(k, v)| k.chars().position(|x| x == c).map(|i| v[i]))
}

/// Sílabas de dos signos: きゃ, しょ, ふぁ, てぃ…
fn pair(a: char, b: char) -> Option<String> {
    let y = match b {
        'ゃ' => "a",
        'ゅ' => "u",
        'ょ' => "o",
        _ => "",
    };
    if !y.is_empty() {
        let head = match a {
            'し' => "sh",
            'ち' => "ch",
            'じ' | 'ぢ' => "j",
            'き' => "ky",
            'ぎ' => "gy",
            'に' => "ny",
            'ひ' => "hy",
            'び' => "by",
            'ぴ' => "py",
            'み' => "my",
            'り' => "ry",
            'て' => "ty",
            'で' => "dy",
            'ふ' => "fy",
            'ゔ' => "vy",
            _ => return None,
        };
        return Some(format!("{head}{y}"));
    }
    let v = match b {
        'ぁ' => "a",
        'ぃ' => "i",
        'ぅ' => "u",
        'ぇ' => "e",
        'ぉ' => "o",
        _ => return None,
    };
    let head = match (a, b) {
        ('ふ', _) => "f",
        ('ゔ', _) => "v",
        ('し', 'ぇ') => "sh",
        ('ち', 'ぇ') => "ch",
        ('じ', 'ぇ') => "j",
        ('つ', _) => "ts",
        ('て', 'ぃ') | ('と', 'ぅ') => "t",
        ('で', 'ぃ') | ('ど', 'ぅ') => "d",
        ('う', 'ぃ' | 'ぇ' | 'ぉ') => "w",
        ('く', _) => "kw",
        _ => return None,
    };
    Some(format!("{head}{v}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reading::{Fix, read_line};

    fn latin(s: &str) -> String {
        read_line(s, Some("ja"), &[]).map(|r| r.latin).unwrap_or_default()
    }

    #[test]
    fn kana_table() {
        for (k, r) in [
            ("トウキョウ", "toukyou"),
            ("タワー", "tawaa"),
            ("がっこう", "gakkou"),
            ("まっちゃ", "matcha"),
            ("しんゆう", "shin'yuu"),
            ("ファイト", "faito"),
            ("パーティー", "paatii"),
            ("ヴァイオリン", "vaiorin"),
            ("ちょっと", "chotto"),
            ("じゅう", "juu"),
            ("さんぽ", "sanpo"),
            ("ウィンク", "winku"),
            ("シェア", "shea"),
            ("つづく", "tsuzuku"),
            ("あっ", "a"),
        ] {
            assert_eq!(to_latin(k), r, "{k}");
        }
    }

    #[test]
    fn sentences() {
        // Frases inventadas con el vocabulario habitual de las canciones.
        let cases = [
            ("君に会いたい", "kimi ni aitai"),
            ("夜の街を歩いて", "yoru no machi o aruite"),
            ("二人で空を見上げていた", "futari de sora o miageteita"),
            ("一人では行けない", "hitori de wa ikenai"),
            ("私は学校へ行った", "watashi wa gakkou e itta"),
            ("明日はきっと晴れるでしょう", "ashita wa kitto hareru deshou"),
            ("何もかも忘れてしまえば", "nanimokamo wasureteshimaeba"),
            ("これは何ですか", "kore wa nan desu ka"),
            ("桜が散る季節に", "sakura ga chiru kisetsu ni"),
            ("手を繋いで走った", "te o tsunaide hashitta"),
            ("涙が止まらない", "namida ga tomaranai"),
            ("心の中で叫んだ", "kokoro no naka de sakenda"),
            ("夢を見ていました", "yume o miteimashita"),
            ("東京タワーの前で", "toukyou tawaa no mae de"),
            ("君が好きだと言えなかった", "kimi ga suki da to ienakatta"),
            ("冷たい雨が降っている", "tsumetai ame ga futteiru"),
            ("こんにちは世界", "konnichiwa sekai"),
            ("もう一度笑ってよ", "mouichido waratte yo"),
            ("星が綺麗な夜", "hoshi ga kirei na yoru"),
            ("Loveと歌った日", "Love to utatta hi"),
        ];
        let bad: Vec<_> = cases.iter().map(|(j, r)| (*j, *r, latin(j))).filter(|(_, r, g)| r != g).collect();
        assert!(bad.is_empty(), "{} de {} mal: {bad:#?}", bad.len(), cases.len());
    }

    #[test]
    fn furigana_only_over_kanji() {
        let r = read_line("食べる人", None, &[]).unwrap();
        let ruby: Vec<_> = r.pieces.iter().flat_map(|p| &p.ruby).map(|r| (r.base.as_str(), r.reading.as_deref())).collect();
        assert_eq!(ruby, [("食", Some("た")), ("べる", None), ("人", Some("ひと"))]);
        assert!(read_line("ありがとう", None, &[]).unwrap().pieces.iter().all(|p| p.ruby.is_empty()));
    }

    #[test]
    fn nothing_is_lost() {
        for t in
            ["  夜に　駆ける (Oh yeah) 〜♪", "「さよなら」…3時まで、ね？", "𠮷野家 😀 です", "ＡＢＣとﾊﾝｶｸ", "", "々", "っっっ"]
        {
            if let Some(r) = read_line(t, Some("ja"), &[]) {
                assert_eq!(r.pieces.iter().map(|p| p.text.as_str()).collect::<String>(), t);
                for p in r.pieces.iter().filter(|p| !p.ruby.is_empty()) {
                    assert_eq!(p.ruby.iter().map(|r| r.base.as_str()).collect::<String>(), p.text);
                }
            }
        }
    }

    #[test]
    fn user_corrections_win() {
        // Lectura inventada, típica de canciones: 運命 leído «sadame».
        let fixes = [Fix { text: "運命".into(), reading: "さだめ".into() }];
        assert_eq!(latin("運命を変える"), "unmei o kaeru");
        let r = read_line("運命を変える運命", None, &fixes).unwrap();
        assert_eq!(r.latin, "sadame o kaeru sadame");
        assert!(r.pieces[0].corrected);
        assert_eq!(r.pieces[0].ruby[0].reading.as_deref(), Some("さだめ"));
    }

    #[test]
    fn other_languages_are_left_alone() {
        assert!(read_line("Hello corazón", Some("ja"), &[]).is_none());
        assert!(read_line("月亮代表我的心", Some("zh"), &[]).is_none());
        assert!(read_line("月", Some("ja"), &[]).is_some());
    }
}
