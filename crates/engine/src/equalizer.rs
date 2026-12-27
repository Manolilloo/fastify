//! Lo que el usuario ha puesto en el ecualizador y sus preajustes. El sonido lo hace `mp_audio::eq`.

use mp_audio::eq::{BANDS, Gains, RANGE};
use mp_core::{ErrorKind, SourceError};
use mp_library::Library;
use serde::{Deserialize, Serialize};
use std::{
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

const KEY: &str = "equalizer";
/// Al arrastrar llegan decenas de cambios por segundo: se escribe cuando paran.
const CALM: Duration = Duration::from_millis(300);
const NAME: usize = 60;

type Bands = [f64; 10];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Preset {
    pub id: String,
    pub name: String,
    pub preamp: f64,
    pub bands: Bands,
    /// Suyo: se puede cambiar de nombre y borrar.
    #[serde(default)]
    pub custom: bool,
}

const FACTORY: [(&str, &str, Bands); 11] = [
    ("flat", "Plano", [0.0; 10]),
    ("bass", "Graves", [6.0, 5.0, 4.0, 2.0, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0]),
    ("less_bass", "Menos graves", [-6.0, -5.0, -3.5, -1.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
    ("voice", "Voz", [-4.0, -3.0, -1.5, 0.0, 2.0, 3.5, 3.5, 2.0, 0.0, -1.0]),
    ("rock", "Rock", [4.0, 3.0, 1.5, 0.0, -1.0, -0.5, 1.0, 2.5, 3.0, 3.0]),
    ("pop", "Pop", [-1.0, 0.5, 2.0, 2.5, 1.5, 0.0, -0.5, 0.5, 1.5, 2.0]),
    ("electronic", "Electrónica", [5.0, 4.0, 1.5, 0.0, -1.5, 0.0, 0.5, 2.0, 3.0, 3.5]),
    ("classical", "Clásica", [2.0, 1.5, 0.5, 0.0, 0.0, 0.0, 0.0, 1.0, 1.5, 2.0]),
    ("acoustic", "Acústica", [2.0, 2.0, 1.5, 0.5, 0.5, 0.5, 1.5, 2.0, 1.5, 1.0]),
    ("night", "Noche", [-8.0, -6.0, -4.0, -1.5, 0.5, 1.5, 1.5, 0.5, -1.0, -2.0]),
    ("headphones", "Auriculares", [3.0, 2.0, 0.5, -0.5, -0.5, 0.0, 1.0, -0.5, 1.0, 1.5]),
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct State {
    enabled: bool,
    preamp: f64,
    bands: Bands,
    custom: Vec<Preset>,
    /// Número del próximo suyo: no se reutilizan.
    next: u32,
}
impl Default for State {
    fn default() -> Self {
        Self { enabled: false, preamp: 0.0, bands: [0.0; 10], custom: Vec::new(), next: 1 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct View {
    pub enabled: bool,
    /// El preajuste que coincide con lo que hay puesto, o `None` si lo ha tocado a mano.
    pub preset: Option<String>,
    pub preamp: f64,
    pub bands: Bands,
    /// Lo que de verdad sube o baja el volumen, contando lo que se quita para no saturar.
    pub gain: f64,
    pub frequencies: Bands,
    pub range: f64,
    pub presets: Vec<Preset>,
}

/// Solo lo que cambia.
#[derive(Clone, Debug, Default)]
pub struct Change {
    pub enabled: Option<bool>,
    pub preset: Option<String>,
    pub preamp: Option<f64>,
    pub bands: Option<Bands>,
}

struct Inner {
    lib: Arc<Library>,
    apply: Box<dyn Fn(Option<Gains>) + Send + Sync>,
    state: Mutex<State>,
    /// Hay cambios sin escribir y quien los escriba.
    saving: Mutex<Saving>,
}
#[derive(Default)]
struct Saving {
    dirty: bool,
    waiting: bool,
}

pub struct Equalizer(Arc<Inner>);

impl Equalizer {
    /// Pone lo que hubiera la última vez.
    pub fn new(lib: Arc<Library>, apply: Box<dyn Fn(Option<Gains>) + Send + Sync>) -> Self {
        let mut s: State = lib.setting(KEY).unwrap_or_default();
        (s.preamp, s.bands) = (clean(s.preamp), s.bands.map(clean));
        let me = Self(Arc::new(Inner { lib, apply, state: Mutex::new(s), saving: Mutex::default() }));
        let s = lock(&me.0.state);
        if s.enabled {
            (me.0.apply)(s.gains());
        }
        drop(s);
        me
    }

    pub fn view(&self) -> View {
        lock(&self.0.state).view()
    }

    /// Se oye ya y se guarda en cuanto deje de moverse.
    pub fn change(&self, c: Change) -> Result<View, SourceError> {
        let mut s = lock(&self.0.state);
        if let Some(id) = &c.preset {
            let p = s.presets().find(|p| p.id == *id).ok_or_else(|| bad("ese preajuste ya no está"))?;
            (s.preamp, s.bands) = (p.preamp, p.bands);
        }
        s.preamp = c.preamp.map_or(s.preamp, clean);
        s.bands = c.bands.map_or(s.bands, |b| b.map(clean));
        s.enabled = c.enabled.unwrap_or(s.enabled);
        // Con el cerrojo cogido: dos cambios seguidos llegan en orden.
        (self.0.apply)(s.gains());
        let v = s.view();
        drop(s);
        self.save_soon();
        Ok(v)
    }

    /// Guarda lo que hay puesto con ese nombre, o encima de `id`.
    pub fn save_preset(&self, name: &str, id: Option<&str>) -> Result<View, SourceError> {
        self.edit(|s| {
            let name = s.free_name(name, id)?;
            let (preamp, bands) = (s.preamp, s.bands);
            if let Some(id) = id {
                let p = s.own(id)?;
                (p.name, p.preamp, p.bands) = (name, preamp, bands);
            } else {
                s.custom.push(Preset { id: format!("own:{}", s.next), name, preamp, bands, custom: true });
                s.next += 1;
            }
            Ok(())
        })
    }
    pub fn rename_preset(&self, id: &str, name: &str) -> Result<View, SourceError> {
        self.edit(|s| {
            let name = s.free_name(name, Some(id))?;
            s.own(id)?.name = name;
            Ok(())
        })
    }
    /// Lo que suena no cambia aunque saliera de él.
    pub fn delete_preset(&self, id: &str) -> Result<View, SourceError> {
        self.edit(|s| {
            s.own(id)?;
            s.custom.retain(|p| p.id != id);
            Ok(())
        })
    }

    fn edit(&self, f: impl FnOnce(&mut State) -> Result<(), SourceError>) -> Result<View, SourceError> {
        let mut s = lock(&self.0.state);
        f(&mut s)?;
        let v = s.view();
        drop(s);
        lock(&self.0.saving).dirty = true;
        self.0.save()?;
        Ok(v)
    }

    fn save_soon(&self) {
        let mut w = lock(&self.0.saving);
        w.dirty = true;
        if w.waiting {
            return;
        }
        let me = self.0.clone();
        let r = std::thread::Builder::new().name("guardar ecualizador".into()).spawn(move || {
            let mut last = lock(&me.state).clone();
            loop {
                std::thread::sleep(CALM);
                let now = lock(&me.state).clone();
                if now == last {
                    break;
                }
                last = now;
            }
            lock(&me.saving).waiting = false;
            let _ = me.save();
        });
        w.waiting = r.is_ok();
    }

    /// Escribe lo que falte. Al cerrar la app.
    pub fn close(&self) {
        let _ = self.0.save();
    }
}

impl Inner {
    fn save(&self) -> Result<(), SourceError> {
        if std::mem::take(&mut lock(&self.saving).dirty) {
            let s = lock(&self.state);
            self.lib.set_setting(KEY, &*s)?;
        }
        Ok(())
    }
}

impl State {
    fn gains(&self) -> Option<Gains> {
        self.enabled.then(|| Gains::new(self.preamp, self.bands))
    }
    fn presets(&self) -> impl Iterator<Item = Preset> {
        let factory = FACTORY.iter().map(|(id, name, bands)| Preset {
            id: (*id).into(),
            name: (*name).into(),
            preamp: 0.0,
            bands: *bands,
            custom: false,
        });
        factory.chain(self.custom.iter().cloned())
    }
    fn own(&mut self, id: &str) -> Result<&mut Preset, SourceError> {
        self.custom.iter_mut().find(|p| p.id == id).ok_or_else(|| bad("ese preajuste no es tuyo o ya no está"))
    }
    /// Un nombre que se pueda distinguir de los demás. `except`: el que se está cambiando.
    fn free_name(&self, name: &str, except: Option<&str>) -> Result<String, SourceError> {
        let name: String = name.trim().chars().take(NAME).collect();
        if name.is_empty() {
            return Err(bad("falta el nombre"));
        }
        let same = |p: &Preset| p.name.to_lowercase() == name.to_lowercase() && Some(p.id.as_str()) != except;
        if self.presets().any(|p| same(&p)) {
            return Err(bad("ya hay un preajuste con ese nombre"));
        }
        Ok(name)
    }
    fn view(&self) -> View {
        let presets: Vec<Preset> = self.presets().collect();
        // Si coincide con varios, mejor el suyo.
        let preset = presets.iter().rev().find(|p| p.bands == self.bands && p.preamp == self.preamp).map(|p| p.id.clone());
        View {
            enabled: self.enabled,
            preset,
            preamp: self.preamp,
            bands: self.bands,
            gain: (Gains::new(self.preamp, self.bands).volume * 10.0).round() / 10.0,
            frequencies: BANDS,
            range: RANGE,
            presets,
        }
    }
}

/// De media en media décima sobra, y así un preajuste guardado coincide consigo mismo.
fn clean(v: f64) -> f64 {
    if v.is_finite() { (v.clamp(-RANGE, RANGE) * 100.0).round() / 100.0 } else { 0.0 }
}
fn bad(m: &str) -> SourceError {
    SourceError::new(ErrorKind::Fatal, m)
}
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
