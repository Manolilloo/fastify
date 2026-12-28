//! El camino hasta la app de Discord de este móvil: el Discord Social SDK, que habla con ella sin cuenta ni permisos.
//! Se carga solo si alguien enciende el ajuste, y se suelta en cuanto no hay nada que enseñar.

use libloading::Library;
use mp_discord::{Account, Wire};
use serde_json::Value;
use std::{
    ffi::c_void,
    io,
    ptr::null_mut,
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicU8, Ordering},
    },
    time::{Duration, Instant},
};

/// El número público de «Fastify» en discord.com/developers. No es una clave.
const APP: u64 = 1586925928217575470;
const NAME: &str = "Fastify";
/// Lo que se espera a que Discord conteste. Si estaba cerrado, Android lo despierta y tarda.
const PATIENCE: Duration = Duration::from_secs(12);

const WAITING: u8 = 0;
const FINE: u8 = 1;
const WRONG: u8 = 2;
/// Solo hay un hilo y una petición a la vez.
static ANSWER: AtomicU8 = AtomicU8::new(WAITING);
/// `Some(None)`: ha contestado que no hay nadie.
static ACCOUNT: Mutex<Option<Option<Account>>> = Mutex::new(None);

/// Todos los objetos del SDK son esto: un puntero suyo.
#[repr(C)]
struct Thing(*mut c_void);
impl Thing {
    fn empty() -> Self {
        Self(null_mut())
    }
}

#[repr(C)]
struct Text {
    ptr: *const u8,
    size: usize,
}
impl From<&str> for Text {
    fn from(t: &str) -> Self {
        Self { ptr: t.as_ptr(), size: t.len() }
    }
}

type Life = unsafe extern "C" fn(*mut Thing);
type PutText = unsafe extern "C" fn(*mut Thing, *const Text);
type PutOwn = unsafe extern "C" fn(*mut Thing, Text);
type PutKind = unsafe extern "C" fn(*mut Thing, i32);
type PutKindAt = unsafe extern "C" fn(*mut Thing, *const i32);
type PutNumber = unsafe extern "C" fn(*mut Thing, u64);
type PutThing = unsafe extern "C" fn(*mut Thing, *mut Thing);
type Told = unsafe extern "C" fn(*mut Thing, *mut c_void);
type Free = unsafe extern "C" fn(*mut c_void);
type Met = unsafe extern "C" fn(*mut Thing, *mut Thing, *mut c_void);
type Who = unsafe extern "C" fn(*mut Thing, u64, Met, Free, *mut c_void);
type GetText = unsafe extern "C" fn(*mut Thing, *mut Text);
type Update = unsafe extern "C" fn(*mut Thing, *mut Thing, Told, Free, *mut c_void);

macro_rules! sdk {
    ($($name:ident: $kind:ty = $symbol:literal;)*) => {
        struct Sdk { $($name: $kind,)* }
        impl Sdk {
            /// # Safety
            /// `lib` tiene que ser el Discord Social SDK 1.10 o posterior, y no descargarse nunca.
            unsafe fn of(lib: &Library) -> Result<Self, libloading::Error> {
                // SAFETY: los tipos son los de `cdiscord.h`.
                unsafe { Ok(Self { $($name: *lib.get(concat!($symbol, "\0").as_bytes())?,)* }) }
            }
        }
    };
}
sdk! {
    run: unsafe extern "C" fn() = "Discord_RunCallbacks";
    client: Life = "Discord_Client_Init";
    drop_client: Life = "Discord_Client_Drop";
    set_app: PutNumber = "Discord_Client_SetApplicationId";
    update: Update = "Discord_Client_UpdateRichPresence";
    who: Who = "Discord_Client_GetDiscordClientConnectedUser";
    drop_user: Life = "Discord_UserHandle_Drop";
    username: GetText = "Discord_UserHandle_Username";
    display: GetText = "Discord_UserHandle_DisplayName";
    free: Free = "Discord_Free";
    clear: Life = "Discord_Client_ClearRichPresence";
    fine: unsafe extern "C" fn(*mut Thing) -> bool = "Discord_ClientResult_Successful";
    drop_result: Life = "Discord_ClientResult_Drop";
    card: Life = "Discord_Activity_Init";
    drop_card: Life = "Discord_Activity_Drop";
    name: PutOwn = "Discord_Activity_SetName";
    kind: PutKind = "Discord_Activity_SetType";
    beside: PutKindAt = "Discord_Activity_SetStatusDisplayType";
    details: PutText = "Discord_Activity_SetDetails";
    state: PutText = "Discord_Activity_SetState";
    set_assets: PutThing = "Discord_Activity_SetAssets";
    set_times: PutThing = "Discord_Activity_SetTimestamps";
    add_button: PutThing = "Discord_Activity_AddButton";
    assets: Life = "Discord_ActivityAssets_Init";
    drop_assets: Life = "Discord_ActivityAssets_Drop";
    image: PutText = "Discord_ActivityAssets_SetLargeImage";
    image_text: PutText = "Discord_ActivityAssets_SetLargeText";
    times: Life = "Discord_ActivityTimestamps_Init";
    drop_times: Life = "Discord_ActivityTimestamps_Drop";
    start: PutNumber = "Discord_ActivityTimestamps_SetStart";
    end: PutNumber = "Discord_ActivityTimestamps_SetEnd";
    button: Life = "Discord_ActivityButton_Init";
    drop_button: Life = "Discord_ActivityButton_Drop";
    label: PutOwn = "Discord_ActivityButton_SetLabel";
    url: PutOwn = "Discord_ActivityButton_SetUrl";
}

/// La respuesta llega dentro de `run`, en este mismo hilo.
unsafe extern "C" fn told(result: *mut Thing, sdk: *mut c_void) {
    // SAFETY: `sdk` es el de `Phone::ask`, que sigue vivo mientras se llama a `run`; el resultado es nuestro y se suelta.
    unsafe {
        let sdk = &*sdk.cast::<Sdk>();
        ANSWER.store(if (sdk.fine)(result) { FINE } else { WRONG }, Ordering::Relaxed);
        (sdk.drop_result)(result);
    }
}

/// Como `told`, con la cuenta de la app de Discord. `user` puede venir vacío.
unsafe extern "C" fn met(result: *mut Thing, user: *mut Thing, sdk: *mut c_void) {
    // SAFETY: lo mismo que en `told`; los textos los reserva el SDK y se le devuelven.
    let found = unsafe {
        let sdk = &*sdk.cast::<Sdk>();
        let read = |get: GetText| {
            let mut t = Text { ptr: std::ptr::null(), size: 0 };
            get(user, &mut t);
            if t.ptr.is_null() {
                return String::new();
            }
            let s = String::from_utf8_lossy(std::slice::from_raw_parts(t.ptr, t.size)).into_owned();
            (sdk.free)(t.ptr.cast_mut().cast());
            s
        };
        let fine = (sdk.fine)(result);
        (sdk.drop_result)(result);
        if user.is_null() {
            None
        } else {
            let mut a = Account { name: read(sdk.display), user: read(sdk.username) };
            // En Android puede venir «Discord User», de relleno. Un usuario de verdad no lleva espacios.
            if a.user.contains(' ') {
                a = Account::default();
            }
            (sdk.drop_user)(user);
            fine.then_some(a)
        }
    };
    *ACCOUNT.lock().unwrap_or_else(PoisonError::into_inner) = Some(found);
}

/// Lo que se le presta al SDK no hay que soltarlo.
unsafe extern "C" fn nothing(_: *mut c_void) {}

struct Phone {
    /// En la memoria para siempre, como la librería: una respuesta tardía aún la mira.
    sdk: &'static Sdk,
    client: Option<Thing>,
}

pub fn open() -> io::Result<Box<dyn Wire>> {
    static SDK: std::sync::OnceLock<Sdk> = std::sync::OnceLock::new();
    let other = |e: &dyn std::fmt::Display| io::Error::other(e.to_string());
    if super::java("discord", &["abre"]).map_err(|e| other(&e.message))? != "si" {
        return Err(io::ErrorKind::NotFound.into());
    }
    if SDK.get().is_none() {
        // SAFETY: es la que acompaña a la app, ya cargada por Java, y se queda para siempre.
        let sdk = unsafe {
            let lib = Library::new("libdiscord_partner_sdk.so").map_err(|e| other(&e))?;
            let sdk = Sdk::of(&lib).map_err(|e| other(&e));
            std::mem::forget(lib);
            sdk?
        };
        let _ = SDK.set(sdk);
    }
    let sdk = SDK.get().ok_or(io::ErrorKind::NotFound)?;
    Ok(Box::new(Phone { sdk, client: None }))
}

impl Phone {
    /// Atiende al SDK hasta que conteste o se acabe la paciencia.
    fn wait<T>(&self, most: Duration, answer: impl Fn() -> Option<T>) -> Option<T> {
        let until = Instant::now() + most;
        loop {
            // SAFETY: siempre desde el hilo de Discord.
            unsafe { (self.sdk.run)() };
            let a = answer();
            if a.is_some() || Instant::now() >= until {
                return a;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    fn client(&mut self) -> *mut Thing {
        let k = self.sdk;
        self.client.get_or_insert_with(|| {
            let mut c = Thing::empty();
            // SAFETY: se crea y se prepara con las funciones del SDK.
            unsafe {
                (k.client)(&mut c);
                (k.set_app)(&mut c, APP);
            }
            c
        })
    }

    /// # Safety
    /// `card` tiene que estar recién hecha con `sdk.card`.
    unsafe fn fill(&self, card: *mut Thing, a: &Value) {
        let k = self.sdk;
        let number = |v: &Value| v.as_u64().unwrap_or(0);
        // SAFETY: cada objeto se crea, se copia dentro de la tarjeta y se suelta; los textos viven más que la llamada, que los copia.
        unsafe {
            // Sin esto pone «Escuchando Game»: aquí el SDK no usa el nombre registrado en Discord.
            (k.name)(card, NAME.into());
            (k.kind)(card, number(&a["type"]) as i32);
            (k.beside)(card, &(number(&a["status_display_type"]) as i32));
            if let Some(t) = a["details"].as_str() {
                (k.details)(card, &Text::from(t));
            }
            if let Some(t) = a["state"].as_str() {
                (k.state)(card, &Text::from(t));
            }
            let (mut assets, mut times) = (Thing::empty(), Thing::empty());
            if let Some(image) = a["assets"]["large_image"].as_str() {
                (k.assets)(&mut assets);
                (k.image)(&mut assets, &Text::from(image));
                if let Some(t) = a["assets"]["large_text"].as_str() {
                    (k.image_text)(&mut assets, &Text::from(t));
                }
                (k.set_assets)(card, &mut assets);
                (k.drop_assets)(&mut assets);
            }
            // El SDK los quiere en milésimas.
            (k.times)(&mut times);
            (k.start)(&mut times, number(&a["timestamps"]["start"]) * 1000);
            if let Some(end) = a["timestamps"]["end"].as_u64() {
                (k.end)(&mut times, end * 1000);
            }
            (k.set_times)(card, &mut times);
            (k.drop_times)(&mut times);
            for b in a["buttons"].as_array().into_iter().flatten() {
                let (Some(label), Some(url)) = (b["label"].as_str(), b["url"].as_str()) else { continue };
                let mut button = Thing::empty();
                (k.button)(&mut button);
                (k.label)(&mut button, label.into());
                (k.url)(&mut button, url.into());
                (k.add_button)(card, &mut button);
                (k.drop_button)(&mut button);
            }
        }
    }

    fn ask(&mut self, a: &Value) -> io::Result<()> {
        let k = self.sdk;
        let client = self.client();
        // SAFETY: el cliente es nuestro, y la tarjeta se crea aquí y se suelta al mandarla.
        unsafe {
            let mut card = Thing::empty();
            (k.card)(&mut card);
            self.fill(&mut card, a);
            ANSWER.store(WAITING, Ordering::Relaxed);
            (k.update)(client, &mut card, told, nothing, std::ptr::from_ref(k).cast_mut().cast());
            (k.drop_card)(&mut card);
        }
        match self.wait(PATIENCE, || Some(ANSWER.load(Ordering::Relaxed)).filter(|a| *a != WAITING)) {
            Some(FINE) => Ok(()),
            Some(_) => Err(io::ErrorKind::ConnectionRefused.into()),
            _ => Err(io::ErrorKind::TimedOut.into()),
        }
    }

    /// Quita la tarjeta y suelta Discord, para no tenerlo despierto sin motivo.
    fn close(&mut self) {
        if let Some(mut c) = self.client.take() {
            // SAFETY: el cliente es nuestro y ya no se usa más.
            unsafe { (self.sdk.clear)(&mut c) };
            self.wait(Duration::from_millis(400), || None::<()>);
            // SAFETY: lo mismo.
            unsafe { (self.sdk.drop_client)(&mut c) };
            self.wait(Duration::from_millis(200), || None::<()>);
        }
    }
}

impl Wire for Phone {
    fn show(&mut self, activity: Option<&Value>) -> io::Result<()> {
        let r = match activity {
            Some(a) => self.ask(a),
            None => {
                self.close();
                Ok(())
            }
        };
        if let Err(e) = &r {
            let _ = super::java("registra", &[&format!("Discord no contesta: {e}")]);
        }
        r
    }

    fn who(&mut self) -> io::Result<Account> {
        let k = self.sdk;
        let client = self.client();
        let answer = || ACCOUNT.lock().unwrap_or_else(PoisonError::into_inner).take();
        answer();
        // SAFETY: el cliente es nuestro y el SDK prestado no se suelta nunca.
        unsafe { (k.who)(client, APP, met, nothing, std::ptr::from_ref(k).cast_mut().cast()) };
        match self.wait(PATIENCE, answer) {
            Some(Some(a)) => Ok(a),
            Some(None) => Err(io::ErrorKind::ConnectionRefused.into()),
            None => Err(io::ErrorKind::TimedOut.into()),
        }
    }
}
impl Drop for Phone {
    fn drop(&mut self) {
        self.close();
    }
}
