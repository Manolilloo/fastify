//! Que el motor web gaste lo justo. Aquí no se toca nada de lo que se ve.

use tauri::{Manager, WebviewWindow, Window};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL, ICoreWebView2_19,
    ICoreWebView2Controller,
};
use windows_core::Interface;

/// Lo primero es lo que ya pone Tauri, que se pierde al dar argumentos propios. Lo último hace que recoja su basura
/// a menudo en vez de dejarla crecer: unos 80 MB menos con la letra puesta y la misma fluidez.
pub const BROWSER: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection \
    --autoplay-policy=no-user-gesture-required --js-flags=--optimize-for-size,--max-semi-space-size=1";

/// Minimizada, la página deja de pintar y suelta lo que puede volver a hacer. La música va aparte y no se entera.
pub fn follow(w: &Window) {
    let Some(page) = w.get_webview_window(w.label()) else { return };
    rest(&page, w.is_minimized().unwrap_or(false));
}

fn set(c: &ICoreWebView2Controller, low: bool) -> windows_core::Result<()> {
    let to = if low { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW } else { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL };
    unsafe { c.CoreWebView2()?.cast::<ICoreWebView2_19>()?.SetMemoryUsageTargetLevel(to) }
}

fn rest(page: &WebviewWindow, resting: bool) {
    let _ = page.with_webview(move |v| unsafe {
        let c = v.controller();
        let mut seen = windows_core::BOOL(0);
        // Cambiar de tamaño avisa a cada paso: solo cuenta cuando de verdad cambia.
        if c.IsVisible(&mut seen).is_err() || seen.as_bool() != resting {
            return;
        }
        let _ = c.SetIsVisible(!resting);
        let _ = set(&c, resting);
    });
}
