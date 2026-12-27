//! El selector de carpetas de Windows.

use windows::Win32::{
    Foundation::HWND,
    System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize,
    },
    UI::Shell::{FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH},
};

/// Espera a que se elija una carpeta. Se llama desde un hilo aparte: `owner` es la ventana que queda detrás.
pub fn pick(owner: isize) -> Option<String> {
    // SAFETY: COM se abre y se cierra en este hilo, el diálogo se suelta antes, y Windows cede la memoria del texto.
    unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let path = (|| {
            let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            d.SetOptions(d.GetOptions()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)?;
            d.Show(Some(HWND(owner as _)))?;
            let name = d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let text = name.to_string();
            CoTaskMemFree(Some(name.0 as _));
            windows::core::Result::Ok(text.ok())
        })();
        if com.is_ok() {
            CoUninitialize();
        }
        path.ok().flatten()
    }
}
