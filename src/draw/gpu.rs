//! Skia on the graphics chip, on a Wayland surface.
use khronos_egl as egl;
use skia_safe::gpu::{self, backend_render_targets, backend_textures, direct_contexts, gl, surfaces, DirectContext, SurfaceOrigin};
use skia_safe::runtime_effect::ChildPtr;
use skia_safe::{AlphaType, BlendMode, Canvas, ColorType, Data, FilterMode, ImageInfo, MipmapMode, Paint, RuntimeEffect, SamplingOptions, TileMode};
use std::ffi::c_void;
use std::os::fd::{FromRawFd, OwnedFd};
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Connection, Proxy};
use wayland_egl::WlEglSurface;

type Egl = egl::DynamicInstance<egl::EGL1_5>;
type SwapWithDamage = extern "system" fn(egl::EGLDisplay, egl::EGLSurface, *const egl::Int, egl::Int) -> egl::Boolean;
/// `EGL_PLATFORM_WAYLAND_KHR`
const WAYLAND: egl::Enum = 0x31D8;
const RGBA8: u32 = 0x8058;
/// What Skia may keep on the chip: glyphs, the shadow, a cover, a layer for fading.
const CACHE: usize = 20 << 20;

/// A picture in memory that Hyprland can paint into.
pub struct Big {
    pub size: (i32, i32),
    pub planes: Vec<Plane>,
    pub modifier: u64,
    texture: u32,
    shared: egl::Image,
    color: ColorType,
    gl: u32,
}
pub struct Plane {
    pub fd: OwnedFd,
    pub offset: u32,
    pub stride: u32,
}
/// Makes a picture up to eight times smaller without losing thin lines: each new pixel is the mean of what lies below it.
const MEAN: &str = "uniform shader from; uniform float2 k;
half4 main(float2 p) {
    half4 sum = half4(0);
    for (int y = 0; y < 4; y++) { for (int x = 0; x < 4; x++) { sum += from.eval((p + (float2(x, y) - 1.5) / 4.0) * k); } }
    return sum / 16.0;
}";

pub struct Gpu {
    context: egl::Context,
    mean: Option<RuntimeEffect>,
    egl: Egl,
    display: egl::Display,
    surface: egl::Surface,
    window: WlEglSurface,
    skia: DirectContext,
    canvas: skia_safe::Surface,
    size: (i32, i32),
    swap: Option<SwapWithDamage>,
}

/// On a laptop with two graphics chips, the one from NVIDIA would be woken up only by looking for a driver, and stay awake.
/// If the screens hang on another one, only that driver is looked at. Call this before there are any threads.
pub fn stay_on_the_chip_of_the_screen() {
    const VAR: &str = "__EGL_VENDOR_LIBRARY_FILENAMES";
    const MESA: &str = "/usr/share/glvnd/egl_vendor.d/50_mesa.json";
    if std::env::var_os(VAR).is_some() || !std::path::Path::new(MESA).exists() {
        return;
    }
    let drivers: Vec<String> = std::fs::read_dir("/sys/class/drm").into_iter().flatten().flatten().filter_map(|e| screen_driver(&e.path())).collect();
    if !drivers.is_empty() && !drivers.iter().any(|d| d == "nvidia") {
        // SAFETY: nothing else runs yet.
        unsafe { std::env::set_var(VAR, MESA) };
    }
}
/// The driver of a screen that is connected: `/sys/class/drm/card2-eDP-2`.
fn screen_driver(p: &std::path::Path) -> Option<String> {
    let on = std::fs::read_to_string(p.join("status")).ok()?;
    let driver = std::fs::canonicalize(p.join("device/device/driver")).ok()?;
    (on.trim() == "connected").then(|| driver.file_name().unwrap_or_default().to_string_lossy().into_owned())
}

impl Gpu {
    pub fn new(conn: &Connection, on: &WlSurface, size: (i32, i32)) -> Result<Gpu, Box<dyn std::error::Error>> {
        // SAFETY: the library of the system, and pointers of a connection that lives as long as the program.
        let egl = unsafe { Egl::load_required()? };
        let native = conn.backend().display_ptr() as *mut c_void;
        let display = unsafe { egl.get_platform_display(WAYLAND, native, &[egl::ATTRIB_NONE])? };
        egl.initialize(display)?;
        egl.bind_api(egl::OPENGL_ES_API)?;
        #[rustfmt::skip]
        let wish = [
            egl::SURFACE_TYPE, egl::WINDOW_BIT,
            egl::RENDERABLE_TYPE, egl::OPENGL_ES3_BIT,
            egl::RED_SIZE, 8, egl::GREEN_SIZE, 8, egl::BLUE_SIZE, 8, egl::ALPHA_SIZE, 8,
            egl::NONE,
        ];
        let config = egl.choose_first_config(display, &wish)?.ok_or("no way to draw with transparency")?;
        let context = egl.create_context(display, config, None, &[egl::CONTEXT_MAJOR_VERSION, 3, egl::NONE])?;
        let window = WlEglSurface::new(on.id(), size.0, size.1)?;
        let surface = unsafe { egl.create_platform_window_surface(display, config, window.ptr() as *mut c_void, &[egl::ATTRIB_NONE])? };
        egl.make_current(display, Some(surface), Some(surface), Some(context))?;
        // Hyprland says when the next frame is due; waiting here as well would hold up everything else.
        egl.swap_interval(display, 0)?;
        let find = |name: &str| egl.get_proc_address(name).map_or(std::ptr::null(), |f| f as *const c_void);
        let interface = gl::Interface::new_load_with(find).ok_or("OpenGL is not complete")?;
        // For free forms Skia would take pictures with several values for each point, which are 80 MB and more.
        let mut how = gpu::ContextOptions::new();
        how.internal_multisample_count = 0;
        let mut skia = direct_contexts::make_gl(interface, Some(&how)).ok_or("Skia cannot use this OpenGL")?;
        skia.set_resource_cache_limit(CACHE);
        let can = egl.query_string(Some(display), egl::EXTENSIONS)?.to_string_lossy().into_owned();
        let swap = ["KHR", "EXT"].into_iter().filter(|s| can.contains(&format!("EGL_{s}_swap_buffers_with_damage"))).find_map(|s| egl.get_proc_address(&format!("eglSwapBuffersWithDamage{s}")));
        // SAFETY: that is how the extension declares it.
        let swap = swap.map(|f| unsafe { std::mem::transmute::<extern "system" fn(), SwapWithDamage>(f) });
        let canvas = wrap(&mut skia, size).ok_or("Skia cannot draw on the surface")?;
        Ok(Gpu { context, mean: None, egl, display, surface, window, skia, canvas, size, swap })
    }
    pub fn resize(&mut self, size: (i32, i32)) {
        if size != self.size {
            self.window.resize(size.0, size.1, 0, 0);
            if let Some(c) = wrap(&mut self.skia, size) {
                (self.canvas, self.size) = (c, size);
            }
        }
    }
    /// Draw a frame and hand it over. `changed`: x, y, width and height of what is different, in pixels from the top left.
    pub fn frame(&mut self, changed: (i32, i32, i32, i32), draw: impl FnOnce(&Canvas)) -> Result<(), egl::Error> {
        let canvas = self.canvas.canvas();
        canvas.clear(skia_safe::Color::TRANSPARENT);
        canvas.save();
        draw(canvas);
        canvas.restore();
        let _ = self.skia.flush_and_submit();
        let (x, y, w, h) = changed;
        let (x, y) = (x.max(0), y.max(0));
        let (w, h) = (w.min(self.size.0 - x), h.min(self.size.1 - y));
        // EGL counts from the bottom.
        let part = [x, self.size.1 - y - h, w, h];
        match self.swap {
            Some(f) if w > 0 && h > 0 && f(self.display.as_ptr(), self.surface.as_ptr(), part.as_ptr(), 1) == egl::TRUE => Ok(()),
            _ => self.egl.swap_buffers(self.display, self.surface),
        }
    }
    fn call<T: Copy>(&self, name: &str) -> Option<T> {
        let f = self.egl.get_proc_address(name)?;
        assert_eq!(size_of::<T>(), size_of_val(&f));
        // SAFETY: a function pointer; whoever asks declares it as the specification does.
        Some(unsafe { std::mem::transmute_copy(&f) })
    }
    /// Memory that can be shared, for a picture in the format that Hyprland asks for. `None`: this driver cannot do that.
    pub fn big(&mut self, size: (i32, i32), format: u32) -> Option<Big> {
        type Gen = extern "system" fn(i32, *mut u32);
        type Bind = extern "system" fn(u32, u32);
        type Storage = extern "system" fn(u32, i32, u32, i32, i32);
        type Query = extern "system" fn(egl::EGLDisplay, egl::EGLImage, *mut i32, *mut i32, *mut u64) -> egl::Boolean;
        type Export = extern "system" fn(egl::EGLDisplay, egl::EGLImage, *mut i32, *mut i32, *mut i32) -> egl::Boolean;
        const TEXTURE: u32 = 0x0DE1;
        const TEXTURE_IMAGE: egl::Enum = 0x30B1;
        let (gl, color) = match &format.to_le_bytes() {
            b"AR24" | b"XR24" => (0x93A1, ColorType::BGRA8888),
            b"AB24" | b"XB24" => (RGBA8, ColorType::RGBA8888),
            b"AB30" | b"XB30" => (0x8059, ColorType::RGBA1010102),
            _ => return None,
        };
        let (make, bind): (Gen, Bind) = (self.call("glGenTextures")?, self.call("glBindTexture")?);
        let storage: Storage = self.call("glTexStorage2DEXT").or_else(|| self.call("glTexStorage2D"))?;
        let (query, export): (Query, Export) = (self.call("eglExportDMABUFImageQueryMESA")?, self.call("eglExportDMABUFImageMESA")?);
        let mut texture = 0;
        make(1, &mut texture);
        bind(TEXTURE, texture);
        storage(TEXTURE, 1, gl, size.0, size.1);
        bind(TEXTURE, 0);
        // It has not noticed any of this.
        self.skia.reset(None);
        // SAFETY: the name of a texture is what this kind of image is made from.
        let shared = self.egl.create_image(self.display, self.context, TEXTURE_IMAGE, unsafe { egl::ClientBuffer::from_ptr(texture as usize as *mut c_void) }, &[egl::ATTRIB_NONE]);
        let Ok(shared) = shared else {
            self.forget(texture);
            return None;
        };
        let mut big = Big { size, planes: vec![], modifier: 0, texture, shared, color, gl };
        let (mut code, mut n) = (0, 0);
        let (mut fds, mut strides, mut offsets) = ([-1; 4], [0; 4], [0; 4]);
        let (d, i) = (self.display.as_ptr(), shared.as_ptr());
        let done = query(d, i, &mut code, &mut n, &mut big.modifier) == egl::TRUE && (1..=4).contains(&n) && export(d, i, fds.as_mut_ptr(), strides.as_mut_ptr(), offsets.as_mut_ptr()) == egl::TRUE;
        if done && fds[0] >= 0 {
            for p in 0..n as usize {
                // Planes in the same memory come with one descriptor. SAFETY: new ones, which are ours from now on.
                let fd = unsafe { OwnedFd::from_raw_fd(if fds[p] >= 0 { fds[p] } else { libc::dup(fds[0]) }) };
                big.planes.push(Plane { fd, offset: offsets[p] as u32, stride: strides[p] as u32 });
            }
            return Some(big);
        }
        self.free(big);
        None
    }
    pub fn free(&mut self, big: Big) {
        let _ = self.skia.flush_and_submit();
        let _ = self.egl.destroy_image(self.display, big.shared);
        self.forget(big.texture);
    }
    fn forget(&mut self, texture: u32) {
        type Delete = extern "system" fn(i32, *const u32);
        if let Some(f) = self.call::<Delete>("glDeleteTextures") {
            f(1, &texture);
        }
        self.skia.reset(None);
    }
    /// A small picture on the chip.
    pub fn small(&mut self, size: (i32, i32)) -> Option<skia_safe::Surface> {
        let info = ImageInfo::new(size, ColorType::RGBA8888, AlphaType::Premul, None);
        surfaces::render_target(&mut self.skia, gpu::Budgeted::No, &info, None, SurfaceOrigin::TopLeft, None, false, false)
    }
    /// The large one, as small as `to`.
    pub fn shrink(&mut self, big: &Big, upside_down: bool, to: &mut skia_safe::Surface) -> Option<()> {
        let info = gl::TextureInfo { target: 0x0DE1, id: big.texture, format: big.gl, protected: gpu::Protected::No };
        // SAFETY: a texture of this context that lives until `free`.
        let texture = unsafe { backend_textures::make_gl(big.size, gpu::Mipmapped::No, info, "window") };
        let origin = if upside_down { SurfaceOrigin::BottomLeft } else { SurfaceOrigin::TopLeft };
        let image = gpu::images::borrow_texture_from(&mut self.skia, &texture, origin, big.color, AlphaType::Premul, None)?;
        if self.mean.is_none() {
            self.mean = RuntimeEffect::make_for_shader(MEAN, None).inspect_err(|e| eprintln!("hyprisle: {e}")).ok();
        }
        let k = [image.width() as f32 / to.width() as f32, image.height() as f32 / to.height() as f32];
        let from = image.to_shader((TileMode::Clamp, TileMode::Clamp), SamplingOptions::new(FilterMode::Linear, MipmapMode::None), None)?;
        let bytes: Vec<u8> = k.iter().flat_map(|k| k.to_ne_bytes()).collect();
        let shader = self.mean.as_ref()?.make_shader(Data::new_copy(&bytes), &[ChildPtr::Shader(from)], None)?;
        let mut p = Paint::default();
        p.set_shader(shader).set_blend_mode(BlendMode::Src);
        to.canvas().draw_paint(&p);
        // Before Hyprland paints the next window into it.
        let _ = self.skia.flush_and_submit();
        Some(())
    }
    /// Give back what was only needed while things moved.
    pub fn rest(&mut self) {
        self.skia.perform_deferred_cleanup(std::time::Duration::from_secs(5), None);
    }
    /// The driver keeps memory that was given back, in case somebody wants it again, and looks what is too old only when
    /// something else is given back. So this takes a little and gives it back.
    pub fn stir(&mut self) {
        if let Some(mut s) = self.small((512, 512)) {
            s.canvas().clear(skia_safe::Color::TRANSPARENT);
        }
        let _ = self.skia.flush_and_submit();
    }
    /// The chip that draws, for `hyprisle status`.
    pub fn name(&self) -> String {
        type GetString = extern "system" fn(u32) -> *const std::ffi::c_char;
        let Some(f) = self.egl.get_proc_address("glGetString") else { return String::new() };
        // SAFETY: as OpenGL declares it; 0x1F01 is GL_RENDERER, and the text lives as long as the context.
        unsafe {
            let p = std::mem::transmute::<extern "system" fn(), GetString>(f)(0x1F01);
            if p.is_null() {
                String::new()
            } else {
                std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned()
            }
        }
    }
}

/// The driver keeps much of what it once had for as long as there is anything of ours at all.
impl Drop for Gpu {
    fn drop(&mut self) {
        self.mean = None;
        self.skia.release_resources_and_abandon();
        let _ = self.egl.make_current(self.display, None, None, None);
        let _ = self.egl.destroy_surface(self.display, self.surface);
        let _ = self.egl.destroy_context(self.display, self.context);
        let _ = self.egl.terminate(self.display);
    }
}

fn wrap(skia: &mut DirectContext, size: (i32, i32)) -> Option<skia_safe::Surface> {
    let info = gl::FramebufferInfo { fboid: 0, format: RGBA8, protected: gpu::Protected::No };
    let target = backend_render_targets::make_gl(size, 0, 0, info);
    surfaces::wrap_backend_render_target(skia, &target, SurfaceOrigin::BottomLeft, ColorType::RGBA8888, None, None)
}
