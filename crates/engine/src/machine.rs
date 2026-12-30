//! Cómo es este ordenador y si ahora mismo está ocupado con algo a pantalla completa.

/// La mejor gráfica: su nombre y su memoria propia, en bytes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Gpu {
    pub name: String,
    pub memory: u64,
}

#[cfg(windows)]
pub fn gpu() -> Gpu {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIFactory1};
    // SAFETY: solo se pregunta; cada objeto se suelta al salir.
    unsafe {
        let Ok(all) = CreateDXGIFactory1::<IDXGIFactory1>() else { return Gpu::default() };
        (0..)
            .map_while(|i| all.EnumAdapters1(i).ok())
            .filter_map(|a| a.GetDesc1().ok())
            .filter(|d| d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0)
            .map(|d| Gpu {
                name: String::from_utf16_lossy(&d.Description).trim_end_matches('\0').trim().to_string(),
                memory: d.DedicatedVideoMemory as u64,
            })
            .max_by_key(|g| g.memory)
            .unwrap_or_default()
    }
}

/// ¿Hay un juego, una película o una presentación a pantalla completa? La propia app no cuenta.
#[cfg(windows)]
pub fn busy() -> bool {
    use windows::Win32::UI::{
        Shell::{QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState},
        WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId},
    };
    // Solo al compilar para pruebas: medir sin esperar a nadie.
    if cfg!(debug_assertions) && std::env::var_os("MP_NO_WAIT").is_some() {
        return false;
    }
    // SAFETY: tres preguntas a Windows, sin nada que soltar.
    unsafe {
        let full = SHQueryUserNotificationState()
            .is_ok_and(|s| [QUNS_BUSY, QUNS_RUNNING_D3D_FULL_SCREEN, QUNS_PRESENTATION_MODE].contains(&s));
        let mut owner = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut owner));
        full && owner != std::process::id()
    }
}

#[cfg(not(windows))]
pub fn gpu() -> Gpu {
    Gpu::default()
}
#[cfg(not(windows))]
pub fn busy() -> bool {
    false
}
