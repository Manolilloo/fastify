//! Sonido envolvente para canciones en estéreo. No es Dolby Atmos: es repartir lo que ya hay.
//!
//! Si Windows aplica sonido espacial a la salida, se le entrega la canción en 7.1, con los costados y la espalda un
//! poco más tarde, y es Windows quien la coloca alrededor. Si no, se abre el estéreo y se cruzan unos ecos muy cortos.
//! Los graves se quedan delante: repartidos suenan sucios.

use crate::spatial::Spatial;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Surround {
    #[default]
    Off,
    Soft,
    Wide,
}

/// Todo entra como estéreo: también lo que venía en mono.
const IN: &str = "aformat=sample_fmts=fltp:channel_layouts=stereo";

impl Surround {
    /// El filtro para `af`, según lo que aplique Windows.
    pub(crate) fn chain(self, by: Spatial) -> Option<String> {
        let placed = !matches!(by, Spatial::Unknown | Spatial::Off);
        let f = match (self, placed) {
            (Self::Off, _) => return None,
            (Self::Soft, true) => around(0.85, (0.45, 0.13), (0.3, 0.1)),
            (Self::Wide, true) => around(0.75, (0.85, 0.25), (0.65, 0.3)),
            (Self::Soft, false) => open(0.95, 0.18, 0.22),
            (Self::Wide, false) => open(1.0, 0.35, 0.4),
        };
        Some(format!("@env:lavfi=[{f}]"))
    }
}

/// Estéreo a 7.1. De cada par: cuánto lleva de su lado y cuánto se le quita del otro.
fn around(front: f64, (side, sx): (f64, f64), (back, bx): (f64, f64)) -> String {
    format!(
        "{IN},pan=7.1|FL={front}*FL|FR={front}*FR|FC=0*FL|LFE=0*FL|BL={back}*FL-{bx}*FR|BR={back}*FR-{bx}*FL\
         |SL={side}*FL-{sx}*FR|SR={side}*FR-{sx}*FL,highpass=f=130:c=BL+BR+SL+SR,adelay=0|0|0|0|23|29|11|15"
    )
}
/// Estéreo más abierto: menos de lo común a los dos lados y un eco del contrario.
fn open(own: f64, other: f64, echo: f64) -> String {
    format!(
        "{IN},pan=quad|FL={own}*FL-{other}*FR|FR={own}*FR-{other}*FL|BL={echo}*FR|BR={echo}*FL,\
         highpass=f=220:c=BL+BR,adelay=0|0|13|19,pan=stereo|FL=FL+BL|FR=FR+BR,aformat=sample_fmts=fltp"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_windows_spatial_gets_eight_channels() {
        assert_eq!(Surround::Off.chain(Spatial::AtmosHeadphones), None);
        for s in [Surround::Soft, Surround::Wide] {
            assert!(s.chain(Spatial::AtmosHeadphones).unwrap().contains("pan=7.1"));
            for by in [Spatial::Off, Spatial::Unknown] {
                assert!(!s.chain(by).unwrap().contains("7.1"));
            }
        }
    }
}
