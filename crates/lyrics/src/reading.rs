//! Lectura de una línea: furigana y letras latinas. Lo que el usuario corrige manda sobre el diccionario.

use crate::{japanese, korean};
use mp_core::text::scripts;
use serde::{Deserialize, Serialize};

/// Trozo de escritura con su lectura encima. `reading` vacío: ya se lee solo.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ruby {
    pub base: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reading: Option<String>,
}

/// Una palabra. Los `text` de una línea, juntos, forman exactamente la línea.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Piece {
    pub text: String,
    /// En letras latinas. Vacío en signos y espacios.
    pub latin: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ruby: Vec<Ruby>,
    /// La ha escrito el usuario.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub corrected: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineReading {
    pub pieces: Vec<Piece>,
    pub latin: String,
}

/// Corrección guardada: en esta canción, `text` se lee `reading` (en kana si es japonés).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fix {
    pub text: String,
    pub reading: String,
}

/// Lee una línea si está en japonés o coreano; `None` si no hace falta.
pub fn read_line(line: &str, language: Option<&str>, fixes: &[Fix]) -> Option<LineReading> {
    let s = scripts(line);
    let japanese = s.kana || (s.han && language == Some("ja"));
    if !japanese && !s.hangul {
        return None;
    }
    let mut pieces = Vec::new();
    for part in split_by_fixes(line, fixes) {
        match part {
            Part::Fixed(text, reading) => {
                let kana = scripts(reading).kana;
                pieces.push(Piece {
                    latin: if kana { japanese::to_latin(reading) } else { reading.to_string() },
                    ruby: if japanese {
                        vec![Ruby { base: text.into(), reading: Some(reading.to_string()) }]
                    } else {
                        Vec::new()
                    },
                    text: text.into(),
                    corrected: true,
                });
            }
            Part::Free(text) if japanese => pieces.extend(japanese::read(text)),
            Part::Free(text) => pieces.extend(korean::read(text)),
        }
    }
    Some(LineReading { latin: join_latin(&pieces), pieces })
}

enum Part<'a> {
    Fixed(&'a str, &'a str),
    Free(&'a str),
}

/// Parte la línea por las correcciones, la más larga primero.
fn split_by_fixes<'a>(line: &'a str, fixes: &'a [Fix]) -> Vec<Part<'a>> {
    let mut out = Vec::new();
    let mut rest = line;
    loop {
        let hit = fixes
            .iter()
            .filter(|f| !f.text.is_empty() && !f.reading.trim().is_empty())
            .filter_map(|f| Some((rest.find(f.text.as_str())?, f)))
            .min_by_key(|(at, f)| (*at, usize::MAX - f.text.len()));
        let Some((at, f)) = hit else { break };
        if at > 0 {
            out.push(Part::Free(&rest[..at]));
        }
        let end = at + f.text.len();
        out.push(Part::Fixed(&rest[at..end], f.reading.trim()));
        rest = &rest[end..];
    }
    if !rest.is_empty() {
        out.push(Part::Free(rest));
    }
    out
}

fn join_latin(p: &[Piece]) -> String {
    let mut out = String::new();
    for x in p {
        if x.latin.is_empty() {
            // Los signos se pegan a la palabra anterior; paréntesis y comillas japonesas se dejan fuera.
            let sign: String = x
                .text
                .chars()
                .filter_map(|c| match c {
                    '、' | ',' => Some(','),
                    '。' | '.' => Some('.'),
                    '！' | '!' => Some('!'),
                    '？' | '?' => Some('?'),
                    '…' => Some('…'),
                    _ => None,
                })
                .collect();
            out.push_str(&sign);
        } else {
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(&x.latin);
        }
    }
    out
}
