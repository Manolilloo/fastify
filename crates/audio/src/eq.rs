//! Ecualizador de diez bandas con los filtros que ya trae libmpv (`equalizer` y `volume`, de ffmpeg).
//!
//! Cada cambio se reparte en pasos pequeños sobre los filtros en marcha: conservan su memoria y no se oye el salto.
//! Los trozos de sonido se parten antes en otros más cortos: los de un FLAC duran 85 y juntarían varios pasos en uno.
//! Al encender, la cadena entra plana y sube; al apagar, vuelve a plana y se quita.

use std::f64::consts::PI;

/// Centro de cada banda, en Hz: una por octava.
pub const BANDS: [f64; 10] = [31.25, 62.5, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0];
/// Lo más que sube o baja cada banda y la preamplificación, en dB.
pub const RANGE: f64 = 12.0;
/// Una octava de ancho.
const Q: f64 = std::f64::consts::SQRT_2;
/// Lo que se mueve cada paso como mucho, en dB. Doce tardan medio segundo.
pub(crate) const STEP: f64 = 0.125;
/// Las que caben sin tocar. Por debajo, la banda de 16 kHz no existe: el filtro no se puede crear y mandarle una orden
/// tumba libmpv. Un archivo así pasa antes a 44.100 Hz.
const RATES: &str = "44100|48000|88200|96000|176400|192000|352800|384000|705600|768000";

/// Parte el sonido sin tocarlo. En trozos muy cortos solo mientras algo se mueve: seguidos costarían un 7 % de un núcleo.
pub(crate) const CUT: &str = "@cut:lavfi=[asetnsamples=n=960:p=0]";
pub(crate) const STILL: &str = "960";
pub(crate) const MOVING: &str = "60";

/// Lo que hacen los filtros en un momento dado, en dB.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Gains {
    pub volume: f64,
    pub bands: [f64; 10],
}

impl Gains {
    /// Las bandas pedidas y el volumen que les toca: el de `preamp`, o menos si con él algo pasaría del máximo.
    pub fn new(preamp: f64, bands: [f64; 10]) -> Self {
        let bands = bands.map(clean);
        Self { volume: clean(preamp).min(-peak(&bands)), bands }
    }

    /// Un paso hacia `to`, todo a la vez y en proporción.
    pub(crate) fn step(self, to: Self) -> Self {
        let far = self.pairs(&to).map(|(a, b)| (b - a).abs()).fold(0.0, f64::max);
        if far <= STEP {
            return to;
        }
        let go = |a: f64, b: f64| a + (b - a) * STEP / far;
        Self { volume: go(self.volume, to.volume), bands: std::array::from_fn(|i| go(self.bands[i], to.bands[i])) }
    }
    fn pairs<'a>(&'a self, o: &'a Self) -> impl Iterator<Item = (f64, f64)> + 'a {
        self.bands.iter().copied().zip(o.bands.iter().copied()).chain([(self.volume, o.volume)])
    }

    /// El filtro para `af`, empezando con estos valores.
    pub(crate) fn chain(&self) -> String {
        let mut s = format!(
            "@{LABEL}:lavfi=[aformat=sample_rates={RATES},volume@pre=volume={}:precision=double:eval=frame",
            db(self.volume)
        );
        for (i, (f, g)) in BANDS.iter().zip(self.bands).enumerate() {
            s += &format!(",equalizer@b{i}=f={f}:t=q:w={Q:.6}:g={g:.4}:r=f64");
        }
        // En coma flotante sencilla, como sale sin ecualizador: la salida de audio no tiene que reabrirse.
        s + &format!(",aformat=sample_fmts=fltp:sample_rates={RATES}]")
    }
}

pub(crate) const LABEL: &str = "eq";
pub(crate) fn db(v: f64) -> String {
    format!("{v:.4}dB")
}
/// De un volumen a otro en los trozos siguientes. El resto de filtros ya suaviza sus cambios; este, por sí solo, no.
pub(crate) fn glide(from: f64, to: f64) -> String {
    let [a, b] = [from, to].map(|v| 10f64.powf(v / 20.0));
    format!("st(1,ld(1)+1);{a:.7}+({:.7})*min(ld(1)/4,1)", b - a)
}
/// Un valor imposible cuenta como cero.
fn clean(v: f64) -> f64 {
    if v.is_finite() { v.clamp(-RANGE, RANGE) } else { 0.0 }
}

/// Cuánto sube o baja un tono de `f` Hz con esas bandas, en dB: la misma cuenta que hacen los filtros.
pub fn response(bands: &[f64; 10], rate: f64, f: f64) -> f64 {
    let w = 2.0 * PI * f / rate;
    let band = |(f0, g): (&f64, &f64)| {
        let w0 = 2.0 * PI * f0 / rate;
        if *g == 0.0 || w0 >= PI {
            return 0.0;
        }
        let (a, alpha) = (10f64.powf(g / 40.0), w0.sin() / (2.0 * Q));
        let size = |x: f64| {
            // |c0 + c1·z⁻¹ + c2·z⁻²|² con c1 = −2·cos(w0).
            let (c0, c1, c2) = (1.0 + x, -2.0 * w0.cos(), 1.0 - x);
            let (re, im) = (c0 + c1 * w.cos() + c2 * (2.0 * w).cos(), c1 * w.sin() + c2 * (2.0 * w).sin());
            re * re + im * im
        };
        10.0 * (size(alpha * a) / size(alpha / a)).log10()
    };
    BANDS.iter().zip(bands).map(band).sum()
}

/// Lo que más sube la curva entera. Bandas vecinas se suman: puede pasar de la más alta.
pub fn peak(bands: &[f64; 10]) -> f64 {
    let points = (0..=240).map(|i| 20.0 * 1000f64.powf(f64::from(i) / 240.0));
    points.flat_map(|f| [44_100.0, 48_000.0].map(|r| response(bands, r, f))).fold(f64::MIN, f64::max)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_makes_room_for_what_goes_up() {
        assert_eq!(Gains::new(0.0, [0.0; 10]), Gains::default());
        let mut one = [0.0; 10];
        one[4] = 6.0;
        assert!((Gains::new(0.0, one).volume + 6.0).abs() < 0.02);
        assert!((Gains::new(5.0, one).volume + 6.0).abs() < 0.02, "la preamplificación no puede hacer que sature");
        assert_eq!(Gains::new(-9.0, one).volume, -9.0);
        // Bajando todo queda sitio para subir el volumen.
        let down = Gains::new(8.0, [-12.0; 10]).volume;
        assert!(down > 0.5, "{down}");
        let all = Gains::new(0.0, [99.0; 10]);
        assert_eq!(all.bands, [12.0; 10]);
        assert!(all.volume < -12.0);
        assert_eq!(Gains::new(f64::NAN, [f64::INFINITY; 10]), Gains::default());
    }

    #[test]
    fn steps_are_small_and_arrive() {
        let to = Gains::new(0.0, std::array::from_fn(|i| if i % 2 == 0 { 12.0 } else { -12.0 }));
        let (mut g, mut n) = (Gains::default(), 0);
        while g != to {
            let next = g.step(to);
            assert!(g.pairs(&next).all(|(a, b)| (a - b).abs() <= STEP + 1e-9));
            (g, n) = (next, n + 1);
        }
        assert!(n <= 130, "{n}");
    }
}
