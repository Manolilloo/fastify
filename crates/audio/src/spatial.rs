//! Si Windows está aplicando sonido espacial (Dolby Atmos, DTS o el suyo) a una salida. Solo mira: no cambia nada.
//! Con él puesto, lo que una app manda en modo compartido lo atraviesa, sea estéreo o multicanal.

use serde::Serialize;
#[cfg(windows)]
use windows::{
    Media::{
        Audio::{SpatialAudioDeviceConfiguration, SpatialAudioFormatSubtype as F},
        Devices::{AudioDeviceRole, MediaDevice},
    },
    core::HSTRING,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Spatial {
    /// Windows no lo ha dicho: no hay que afirmar nada.
    #[default]
    Unknown,
    Off,
    AtmosHeadphones,
    AtmosHomeTheater,
    AtmosSpeakers,
    Dts,
    WindowsSonic,
    /// Hay uno puesto que no conocemos.
    Other,
}

#[cfg(not(windows))]
pub fn spatial(_: Option<&str>) -> Spatial {
    Spatial::Unknown
}

/// `device`: el `id` de una salida nuestra. `None`: la predeterminada de Windows.
#[cfg(windows)]
pub fn spatial(device: Option<&str>) -> Spatial {
    ask(device).unwrap_or_default()
}

#[cfg(windows)]
fn ask(device: Option<&str>) -> windows::core::Result<Spatial> {
    let id = match device {
        Some(d) => HSTRING::from(windows_id(d)),
        None => MediaDevice::GetDefaultAudioRenderId(AudioDeviceRole::Default)?,
    };
    let now = SpatialAudioDeviceConfiguration::GetForDeviceId(&id)?.ActiveSpatialAudioFormat()?.to_string_lossy();
    if now.trim_matches(['{', '}', '0', '-']).is_empty() {
        return Ok(Spatial::Off);
    }
    // Una versión de Windows que no conozca alguno no impide reconocer los demás.
    let known = [
        (F::DolbyAtmosForHeadphones(), Spatial::AtmosHeadphones),
        (F::DolbyAtmosForHomeTheater(), Spatial::AtmosHomeTheater),
        (F::DolbyAtmosForSpeakers(), Spatial::AtmosSpeakers),
        (F::DTSHeadphoneX(), Spatial::Dts),
        (F::DTSXUltra(), Spatial::Dts),
        (F::DTSXForHomeTheater(), Spatial::Dts),
        (F::WindowsSonic(), Spatial::WindowsSonic),
    ];
    let same = |id: &windows::core::Result<HSTRING>| id.as_ref().is_ok_and(|i| i.to_string_lossy().eq_ignore_ascii_case(&now));
    Ok(known.iter().find(|k| same(&k.0)).map_or(Spatial::Other, |k| k.1))
}

/// mpv llama a las salidas `wasapi/{…}`; Windows, por la ruta entera del dispositivo.
#[cfg(windows)]
fn windows_id(d: &str) -> String {
    let d = d.strip_prefix("wasapi/").unwrap_or(d);
    format!(r"\\?\SWD#MMDEVAPI#{{0.0.0.00000000}}.{d}#{{e6327cad-dcec-4949-ae8a-991e976a79d2}}")
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn device_names() {
        let id = "{0df04667-5687-4d04-a2c5-3781da6047a8}";
        let want =
            r"\\?\SWD#MMDEVAPI#{0.0.0.00000000}.{0df04667-5687-4d04-a2c5-3781da6047a8}#{e6327cad-dcec-4949-ae8a-991e976a79d2}";
        assert_eq!(windows_id(&format!("wasapi/{id}")), want);
    }

    #[test]
    fn what_is_not_there_is_not_guessed() {
        let s = spatial(Some("wasapi/{00000000-0000-0000-0000-000000000000}"));
        assert!(matches!(s, Spatial::Unknown | Spatial::Off), "{s:?}");
    }

    /// Lo que dice Windows de cada salida de este PC.
    #[test]
    #[ignore = "depende del PC"]
    fn this_pc() {
        println!("predeterminada: {:?}", spatial(None));
    }
}
