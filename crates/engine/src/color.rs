//! El color de una portada, listo para usarse sobre fondo oscuro. Se trabaja en OKLab, donde aclarar un color no
//! le cambia el tono.

/// El fondo más claro sobre el que tiene que leerse: #1c1c1c.
const DARK: f32 = 0.0116;
/// Contraste mínimo de las normas de accesibilidad para texto normal.
const CONTRAST: f32 = 4.5;
/// Para portadas en blanco y negro o ilegibles.
pub const NEUTRAL: &str = "#c4c4c8";

fn linear(c: u8) -> f32 {
    let c = f32::from(c) / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}
fn encoded(c: f32) -> u8 {
    let c = if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
    (c * 255.0).round().clamp(0.0, 255.0) as u8
}

fn to_lab(p: [u8; 3]) -> [f32; 3] {
    let [r, g, b] = p.map(linear);
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

fn to_linear([l, a, b]: [f32; 3]) -> [f32; 3] {
    let x = (l + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let y = (l - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let z = (l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    [
        4.076_741_7 * x - 3.307_711_6 * y + 0.230_969_94 * z,
        -1.268_438 * x + 2.609_757_4 * y - 0.341_319_4 * z,
        -0.004_196_086 * x - 0.703_418_6 * y + 1.707_614_7 * z,
    ]
}

/// Contraste de un color con el fondo oscuro.
pub fn contrast(p: [u8; 3]) -> f32 {
    let [r, g, b] = p.map(linear);
    (0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05) / (DARK + 0.05)
}

/// Aclara lo justo para que se lea, sin cambiar de tono ni pasarse de vivo.
fn readable([l, a, b]: [f32; 3]) -> [u8; 3] {
    let mut l = l.clamp(0.55, 0.88);
    loop {
        let mut k = 1.0;
        // Si no cabe en pantalla con ese brillo, se le baja la viveza, no el tono.
        let rgb = loop {
            let c = to_linear([l, a * k, b * k]);
            if k < 0.02 || c.iter().all(|x| (-0.001..=1.001).contains(x)) {
                break c.map(encoded);
            }
            k *= 0.94;
        };
        if contrast(rgb) >= CONTRAST || l >= 1.0 {
            return rgb;
        }
        l += 0.01;
    }
}

/// El color que manda en una imagen. `None` si no se puede leer.
pub fn of_image(bytes: &[u8]) -> Option<String> {
    let mut r = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut limits = image::Limits::default();
    (limits.max_image_width, limits.max_image_height, limits.max_alloc) = (Some(8000), Some(8000), Some(256 << 20));
    r.limits(limits);
    let small = r.decode().ok()?.thumbnail(64, 64).to_rgb8();
    // Cada pixel vota por su tono, con más peso cuanto más vivo. Se eligen 24 tonos.
    let mut bins = [[0f32; 4]; 24];
    for p in small.pixels() {
        let [l, a, b] = to_lab(p.0);
        let chroma = a.hypot(b);
        if chroma < 0.03 || l < 0.15 {
            continue;
        }
        let i = ((b.atan2(a) / std::f32::consts::TAU + 1.0).fract() * 24.0) as usize % 24;
        let w = chroma;
        for (s, v) in bins[i].iter_mut().zip([w, l * w, a * w, b * w]) {
            *s += v;
        }
    }
    // Con sus vecinos: un tono en la frontera no se parte en dos.
    let sum = |i: usize| -> [f32; 4] { std::array::from_fn(|k| bins[(i + 23) % 24][k] + bins[i][k] + bins[(i + 1) % 24][k]) };
    let best = (0..24).map(sum).max_by(|a, b| a[0].total_cmp(&b[0]))?;
    // Unas motas de color en una portada gris no son su color.
    if best[0] < small.pixels().len() as f32 * 0.002 {
        return Some(NEUTRAL.into());
    }
    let [r, g, b] = readable([best[1] / best[0], best[2] / best[0], best[3] / best[0]]);
    Some(format!("#{r:02x}{g:02x}{b:02x}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(f: impl Fn(u32, u32) -> [u8; 3]) -> Vec<u8> {
        let mut v = std::io::Cursor::new(Vec::new());
        image::RgbImage::from_fn(80, 80, |x, y| image::Rgb(f(x, y))).write_to(&mut v, image::ImageFormat::Png).unwrap();
        v.into_inner()
    }
    fn rgb(s: &str) -> [u8; 3] {
        [1, 3, 5].map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
    }

    #[test]
    fn always_readable_and_keeps_its_hue() {
        // Puros, muy oscuros y muy claros.
        for c in [[255, 0, 0], [0, 0, 255], [0, 255, 0], [40, 0, 60], [10, 30, 70], [90, 20, 10], [255, 250, 180], [255, 0, 255]]
        {
            let got = rgb(&of_image(&image(|_, _| c)).unwrap());
            assert!(contrast(got) >= CONTRAST, "{c:?} da {got:?}, contraste {}", contrast(got));
            let hue = |p| {
                let [_, a, b] = to_lab(p);
                b.atan2(a)
            };
            let d = (hue(c) - hue(got)).abs();
            assert!(d.min(std::f32::consts::TAU - d) < 0.15, "{c:?} cambia de tono: {got:?}");
        }
    }

    #[test]
    fn the_color_that_stands_out_wins() {
        // Mucho gris y un cuarto de rojo: rojo.
        let [r, g, b] = rgb(&of_image(&image(|x, _| if x < 20 { [200, 30, 30] } else { [90, 90, 90] })).unwrap());
        assert!(r > g + 40 && r > b + 40);
        // Blanco y negro, o cuatro motas de color: neutro.
        assert_eq!(of_image(&image(|x, y| [((x * y) % 256) as u8; 3])).unwrap(), NEUTRAL);
        assert_eq!(of_image(&image(|x, y| if x + y == 0 { [255, 0, 0] } else { [30, 30, 30] })).unwrap(), NEUTRAL);
        assert!(contrast(rgb(NEUTRAL)) > CONTRAST);
        assert_eq!(of_image(b"no es una imagen"), None);
    }
}
