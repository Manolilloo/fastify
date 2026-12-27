//! Normalización de títulos y artistas en cualquier alfabeto.

use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

/// Minúsculas, sin tildes latinas, sin puntuación y con el katakana pasado a hiragana.
/// Solo sirve para comparar: nunca se enseña.
pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.nfkc().flat_map(char::to_lowercase).nfd() {
        let c = match c {
            // Los signos sonoros del japonés cambian la palabra (か/が): no son tildes.
            '\u{3099}' | '\u{309A}' => c,
            _ if is_combining_mark(c) => continue,
            '\u{30A1}'..='\u{30F6}' => char::from_u32(c as u32 - 0x60).unwrap_or(c),
            'ß' => {
                out.push_str("ss");
                continue;
            }
            'ø' => 'o',
            'æ' => 'a',
            'ł' => 'l',
            'đ' => 'd',
            'ı' => 'i',
            '\'' | '’' | '‘' | '`' | '´' => continue,
            '&' => {
                out.push_str(" and ");
                continue;
            }
            'ー' => 'ー',
            _ if c.is_alphanumeric() => c,
            _ => ' ',
        };
        out.push(c);
    }
    let joined: String = out.split_whitespace().collect::<Vec<_>>().join(" ");
    joined.nfc().collect()
}

/// Une las letras con sus signos: algunas fuentes mandan «か» y «゛» por separado.
pub fn compose(s: &str) -> String {
    s.nfc().collect()
}

/// Parecido entre 0 y 1 de dos textos ya normalizados.
pub fn similarity(a: &str, b: &str) -> f32 {
    if a == b {
        return 1.0;
    }
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().filter(|c| *c != ' ').collect(), b.chars().filter(|c| *c != ' ').collect());
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    if a == b {
        return 1.0;
    }
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut diag = prev[0];
        prev[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cost = if ca == cb { diag } else { diag + 1 };
            diag = prev[j + 1];
            prev[j + 1] = cost.min(diag + 1).min(prev[j] + 1);
        }
    }
    1.0 - prev[b.len()] as f32 / a.len().max(b.len()) as f32
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Scripts {
    pub latin: bool,
    pub kana: bool,
    pub han: bool,
    pub hangul: bool,
}

pub fn is_hiragana(c: char) -> bool {
    matches!(c, '\u{3041}'..='\u{309F}')
}
pub fn is_katakana(c: char) -> bool {
    matches!(c, '\u{30A0}'..='\u{30FF}' | '\u{31F0}'..='\u{31FF}' | '\u{FF66}'..='\u{FF9F}')
}
pub fn is_han(c: char) -> bool {
    matches!(c, '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}' | '\u{20000}'..='\u{2FA1F}' | '々')
}
pub fn is_hangul(c: char) -> bool {
    matches!(c, '\u{AC00}'..='\u{D7A3}' | '\u{1100}'..='\u{11FF}' | '\u{3131}'..='\u{318E}')
}

pub fn scripts(s: &str) -> Scripts {
    let mut r = Scripts::default();
    for c in s.chars() {
        r.kana |= is_hiragana(c) || (is_katakana(c) && c != '・' && c != 'ー');
        r.han |= is_han(c);
        r.hangul |= is_hangul(c);
        r.latin |= c.is_alphabetic() && (c as u32) < 0x250;
    }
    r
}

impl Scripts {
    pub fn asian(self) -> bool {
        self.kana || self.han || self.hangul
    }
    /// No comparten ningún alfabeto: comparar letra a letra no dice nada.
    pub fn disjoint(self, o: Scripts) -> bool {
        !((self.latin && o.latin)
            || (self.kana && o.kana)
            || (self.han && o.han)
            || (self.hangul && o.hangul)
            || (self.kana && o.han)
            || (self.han && o.kana))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fold_keeps_what_matters() {
        assert_eq!(fold("Corazón Partío"), "corazon partio");
        assert_eq!(fold("ＹＯＡＳＯＢＩ「アイドル」"), "yoasobi あいどる");
        assert_ne!(fold("か"), fold("が"));
        assert_eq!(fold("Don’t Stop"), fold("Don't Stop"));
        assert_eq!(fold("봄날"), "봄날");
        assert_eq!(fold("Simon & Garfunkel"), "simon and garfunkel");
    }

    #[test]
    fn similarity_bounds() {
        assert_eq!(similarity("abc", "abc"), 1.0);
        assert_eq!(similarity("", "abc"), 0.0);
        assert!(similarity("bohemian rhapsody", "bohemian rapsody") > 0.9);
    }

    #[test]
    fn disjoint_scripts() {
        assert!(scripts("米津玄師").disjoint(scripts("Kenshi Yonezu")));
        assert!(!scripts("アイドル").disjoint(scripts("夜に")));
    }
}
