//! A private WGL context for the native renderer and video export tests.
#![expect(
    clippy::unwrap_used,
    reason = "Windows-only test harness module gated by cfg(all(test, windows))"
)]
use eframe::glow::{self, HasContext as _};
use glutin::{
    config::ConfigTemplateBuilder,
    context::{ContextApi, ContextAttributesBuilder, GlProfile, Version},
    display::{Display, DisplayApiPreference},
    prelude::*,
    surface::{SurfaceAttributesBuilder, WindowSurface},
};
use raw_window_handle::{
    RawDisplayHandle, RawWindowHandle, Win32WindowHandle, WindowsDisplayHandle,
};
use std::{
    ffi::CString,
    num::NonZeroIsize,
    sync::{Arc, Mutex},
};
use windows::{
    Win32::{
        Foundation::{HINSTANCE, HWND},
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WS_POPUP},
    },
    core::w,
};

struct HiddenWindow(HWND);

impl Drop for HiddenWindow {
    fn drop(&mut self) {
        // SAFETY: `self.0` was created on this thread and is destroyed once after WGL objects drop.
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}

/// WGL needs a native window to resolve extension functions. Never show it.
/// Serialize contexts to avoid competing for the GPU and 4K texture memory.
pub(super) fn with_gl(test: impl FnOnce(&Arc<glow::Context>)) {
    static GPU: Mutex<()> = Mutex::new(());
    let _guard = super::lock_ok(&GPU);
    // Keep the module and window handles valid until all WGL objects drop.
    // SAFETY: Passing `None` queries the current process module handle.
    let instance = unsafe { GetModuleHandleW(None) }.unwrap();
    // SAFETY: `STATIC` is a built-in Win32 class, `instance` is valid, and `HiddenWindow` owns
    // the HWND.
    let hwnd = unsafe {
        CreateWindowExW(
            Default::default(),
            w!("STATIC"),
            w!("MixJam renderer test"),
            WS_POPUP,
            0,
            0,
            256,
            144,
            None,
            None,
            HINSTANCE(instance.0),
            None,
        )
    };
    let window = HiddenWindow(hwnd);
    let mut raw = Win32WindowHandle::new(NonZeroIsize::new(window.0.0).expect("hidden window"));
    raw.hinstance = NonZeroIsize::new(instance.0);
    let handle = RawWindowHandle::Win32(raw);
    // SAFETY: `window` remains alive for the full lifetime of `display`, `context`, and `surface`.
    let display = unsafe {
        Display::new(
            RawDisplayHandle::Windows(WindowsDisplayHandle::new()),
            DisplayApiPreference::Wgl(Some(handle)),
        )
    }
    .unwrap();
    let template = ConfigTemplateBuilder::new()
        .compatible_with_native_window(handle)
        .build();
    // SAFETY: `display` and `handle` are valid WGL handles on the current thread.
    let config = unsafe { display.find_configs(template) }
        .unwrap()
        .next()
        .expect("WGL format");
    let attrs = ContextAttributesBuilder::new()
        .with_profile(GlProfile::Core)
        .with_context_api(ContextApi::OpenGl(Some(Version::new(3, 3))))
        .build(Some(handle));
    // SAFETY: `config` belongs to `display` and `handle` refers to the live `HiddenWindow`.
    let context = unsafe { display.create_context(&config, &attrs) }.expect("OpenGL 3.3 core");
    let attrs = SurfaceAttributesBuilder::<WindowSurface>::new().build(
        handle,
        256.try_into().unwrap(),
        144.try_into().unwrap(),
    );
    // SAFETY: `config` belongs to `display` and `window` outlives `surface`.
    let surface = unsafe { display.create_window_surface(&config, &attrs) }.unwrap();
    let current = context.make_current(&surface).unwrap();
    // SAFETY: `current` is an active OpenGL 3.3 core context bound to this thread.
    let gl = unsafe {
        glow::Context::from_loader_function(|name| {
            display.get_proc_address(&CString::new(name).unwrap())
        })
    };
    let gl = Arc::new(gl);
    test(&gl);
    // SAFETY: The OpenGL 3.3 context is still current on this thread.
    let error = unsafe { gl.get_error() };
    assert_eq!(error, glow::NO_ERROR);
    current.make_not_current().unwrap();
}

#[test]
fn offscreen_target_restores_the_clear_color_and_releases_both_objects() {
    with_gl(|gl| {
        // SAFETY: `with_gl` binds a current OpenGL 3.3 context; `target` is created and deleted
        // once here.
        unsafe {
            let expected = [0.125, 0.25, 0.5, 1.0];
            gl.clear_color(expected[0], expected[1], expected[2], expected[3]);
            let target = super::party::create_rgba_target(gl, [128, 72]).unwrap();
            let mut color = [0.0; 4];
            gl.get_parameter_f32_slice(glow::COLOR_CLEAR_VALUE, &mut color);
            assert_eq!(color, expected);
            assert!(gl.is_framebuffer(target.fbo) && gl.is_texture(target.tex));
            gl.delete_framebuffer(target.fbo);
            gl.delete_texture(target.tex);
            assert!(!gl.is_framebuffer(target.fbo) && !gl.is_texture(target.tex));
        }
    });
}
