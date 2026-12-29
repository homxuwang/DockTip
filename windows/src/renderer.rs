use std::ffi::c_void;
use std::ptr;

use crate::effects::PixelBuffer;
use crate::rig::{Prim, RigFrame, Uniforms};
use crate::win32::{self, BITMAPINFO, BITMAPINFOHEADER, HBITMAP, HDC, HGDIOBJ, HRESULT};

const SHADER_SRC: &[u8] = include_bytes!("../cat.hlsl");

/// Top-down 32-bit premultiplied BGRA DIB surface shared between D3D11 readback and UpdateLayeredWindow.
pub struct Surface {
    pub w: i32,
    pub h: i32,
    pub bits: *mut u8,
    pub dc: HDC,
    dib: HBITMAP,
    old: HGDIOBJ,
}

impl Surface {
    pub fn new(w: i32, h: i32) -> Result<Self, String> {
        unsafe {
            let dc = win32::CreateCompatibleDC(ptr::null_mut());
            let bmi = BITMAPINFO {
                header: BITMAPINFOHEADER {
                    bi_size: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    bi_width: w,
                    bi_height: -h, // top-down
                    bi_planes: 1,
                    bi_bit_count: 32,
                    ..Default::default()
                },
                colors: [0],
            };
            let mut bits: *mut c_void = ptr::null_mut();
            let dib = win32::CreateDIBSection(dc, &bmi, 0, &mut bits, ptr::null_mut(), 0);
            if dib.is_null() || bits.is_null() {
                win32::DeleteDC(dc);
                return Err(format!("CreateDIBSection failed for {w}x{h}"));
            }
            let old = win32::SelectObject(dc, dib);
            Ok(Self {
                w,
                h,
                bits: bits as *mut u8,
                dc,
                dib,
                old,
            })
        }
    }

    pub fn clear(&mut self) {
        unsafe {
            ptr::write_bytes(self.bits, 0, (self.w * self.h * 4) as usize);
        }
    }

    pub fn pixel_buffer(&mut self) -> PixelBuffer<'_> {
        let len = (self.w * self.h * 4) as usize;
        let slice = unsafe { std::slice::from_raw_parts_mut(self.bits, len) };
        PixelBuffer {
            w: self.w,
            h: self.h,
            pixels: slice,
        }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            win32::SelectObject(self.dc, self.old);
            win32::DeleteObject(self.dib);
            win32::DeleteDC(self.dc);
        }
    }
}

#[repr(C)]
struct Tex2DDesc {
    w: u32,
    h: u32,
    mips: u32,
    array: u32,
    format: u32,
    sample_count: u32,
    sample_quality: u32,
    usage: u32,
    bind: u32,
    cpu: u32,
    misc: u32,
}

#[repr(C)]
struct BufDesc {
    size: u32,
    usage: u32,
    bind: u32,
    cpu: u32,
    misc: u32,
    stride: u32,
}

#[repr(C)]
struct MappedSubresource {
    data: *mut u8,
    row_pitch: u32,
    depth_pitch: u32,
}

#[repr(C)]
struct Viewport {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    min_d: f32,
    max_d: f32,
}

#[link(name = "d3d11")]
extern "system" {
    fn D3D11CreateDevice(
        adapter: *mut c_void,
        driver_type: u32,
        software: *mut c_void,
        flags: u32,
        levels: *const u32,
        n_levels: u32,
        sdk: u32,
        dev: *mut *mut c_void,
        level: *mut u32,
        ctx: *mut *mut c_void,
    ) -> HRESULT;
}

#[link(name = "d3dcompiler_47")]
extern "system" {
    fn D3DCompile(
        src: *const u8,
        src_size: usize,
        source_name: *const u8,
        defines: *const c_void,
        include: *const c_void,
        entry: *const u8,
        target: *const u8,
        flags1: u32,
        flags2: u32,
        code: *mut *mut c_void,
        errors: *mut *mut c_void,
    ) -> HRESULT;
}

#[inline]
unsafe fn vtbl(obj: *mut c_void, idx: usize) -> *const c_void {
    let table = *(obj as *const *const *const c_void);
    *table.add(idx)
}

unsafe fn release(ptr: &mut *mut c_void) {
    if !ptr.is_null() {
        let f: extern "system" fn(*mut c_void) -> u32 = std::mem::transmute(vtbl(*ptr, 2));
        f(*ptr);
        *ptr = ptr::null_mut();
    }
}

unsafe fn blob_ptr(blob: *mut c_void) -> *const u8 {
    let f: extern "system" fn(*mut c_void) -> *const u8 = std::mem::transmute(vtbl(blob, 3));
    f(blob)
}

unsafe fn blob_size(blob: *mut c_void) -> usize {
    let f: extern "system" fn(*mut c_void) -> usize = std::mem::transmute(vtbl(blob, 4));
    f(blob)
}

struct RenderTarget {
    w: i32,
    h: i32,
    tex: *mut c_void,
    rtv: *mut c_void,
    staging: *mut c_void,
}

impl Drop for RenderTarget {
    fn drop(&mut self) {
        unsafe {
            release(&mut self.rtv);
            release(&mut self.tex);
            release(&mut self.staging);
        }
    }
}

/// Direct3D 11 GPU renderer for cat.hlsl, with automatic WARP software fallback.
pub struct Renderer {
    dev: *mut c_void,
    ctx: *mut c_void,
    vs: *mut c_void,
    ps: *mut c_void,
    cb_u: *mut c_void,
    cb_p: *mut c_void,
    target: Option<RenderTarget>,
}

impl Renderer {
    pub fn new() -> Result<Self, String> {
        let mut r = Self {
            dev: ptr::null_mut(),
            ctx: ptr::null_mut(),
            vs: ptr::null_mut(),
            ps: ptr::null_mut(),
            cb_u: ptr::null_mut(),
            cb_p: ptr::null_mut(),
            target: None,
        };
        r.init()?;
        Ok(r)
    }

    fn init(&mut self) -> Result<(), String> {
        unsafe {
            let mut level = 0u32;
            // Try hardware (1), fall back to WARP software renderer (5)
            let mut hr = D3D11CreateDevice(
                ptr::null_mut(),
                1,
                ptr::null_mut(),
                0x20, // BGRA support
                ptr::null(),
                0,
                7,
                &mut self.dev,
                &mut level,
                &mut self.ctx,
            );
            if hr < 0 {
                hr = D3D11CreateDevice(
                    ptr::null_mut(),
                    5,
                    ptr::null_mut(),
                    0x20,
                    ptr::null(),
                    0,
                    7,
                    &mut self.dev,
                    &mut level,
                    &mut self.ctx,
                );
            }
            if hr < 0 {
                return Err(format!("D3D11CreateDevice failed: 0x{:08X}", hr as u32));
            }

            let mut vs_blob = Self::compile(b"vs\0", b"vs_4_0\0")?;
            let mut ps_blob = Self::compile(b"fs\0", b"ps_4_0\0")?;

            let make_vs: extern "system" fn(*mut c_void, *const u8, usize, *mut c_void, *mut *mut c_void) -> HRESULT =
                std::mem::transmute(vtbl(self.dev, 12));
            let make_ps: extern "system" fn(*mut c_void, *const u8, usize, *mut c_void, *mut *mut c_void) -> HRESULT =
                std::mem::transmute(vtbl(self.dev, 15));

            let hr_vs = make_vs(self.dev, blob_ptr(vs_blob), blob_size(vs_blob), ptr::null_mut(), &mut self.vs);
            let hr_ps = make_ps(self.dev, blob_ptr(ps_blob), blob_size(ps_blob), ptr::null_mut(), &mut self.ps);
            release(&mut vs_blob);
            release(&mut ps_blob);
            if hr_vs < 0 || hr_ps < 0 {
                return Err("Creating D3D11 shaders failed".into());
            }

            self.cb_u = self.create_buffer(std::mem::size_of::<Uniforms>())?;
            self.cb_p = self.create_buffer(std::mem::size_of::<Prim>() * 100)?;
            Ok(())
        }
    }

    unsafe fn compile(entry: &[u8], target: &[u8]) -> Result<*mut c_void, String> {
        let mut code = ptr::null_mut();
        let mut err = ptr::null_mut();
        let hr = D3DCompile(
            SHADER_SRC.as_ptr(),
            SHADER_SRC.len(),
            b"cat.hlsl\0".as_ptr(),
            ptr::null(),
            ptr::null(),
            entry.as_ptr(),
            target.as_ptr(),
            1 << 15, // Optimization level 3
            0,
            &mut code,
            &mut err,
        );
        if hr < 0 {
            let msg = if !err.is_null() {
                let s = std::slice::from_raw_parts(blob_ptr(err), blob_size(err));
                let out = String::from_utf8_lossy(s).into_owned();
                release(&mut err);
                out
            } else {
                format!("0x{:08X}", hr as u32)
            };
            return Err(format!("HLSL compile error: {msg}"));
        }
        release(&mut err);
        Ok(code)
    }

    unsafe fn create_buffer(&self, size: usize) -> Result<*mut c_void, String> {
        let desc = BufDesc {
            size: ((size + 15) / 16 * 16) as u32,
            usage: 0,
            bind: 4, // D3D11_BIND_CONSTANT_BUFFER
            cpu: 0,
            misc: 0,
            stride: 0,
        };
        let mut out = ptr::null_mut();
        let f: extern "system" fn(*mut c_void, *const BufDesc, *const c_void, *mut *mut c_void) -> HRESULT =
            std::mem::transmute(vtbl(self.dev, 3));
        let hr = f(self.dev, &desc, ptr::null(), &mut out);
        if hr < 0 {
            return Err(format!("CreateBuffer failed: 0x{:08X}", hr as u32));
        }
        Ok(out)
    }

    unsafe fn ensure_target(&mut self, w: i32, h: i32) -> Result<&RenderTarget, String> {
        let matches = self.target.as_ref().map_or(false, |t| t.w == w && t.h == h);
        if !matches {
            self.target = None;
            let make_tex: extern "system" fn(*mut c_void, *const Tex2DDesc, *const c_void, *mut *mut c_void) -> HRESULT =
                std::mem::transmute(vtbl(self.dev, 5));
            let make_rtv: extern "system" fn(*mut c_void, *mut c_void, *const c_void, *mut *mut c_void) -> HRESULT =
                std::mem::transmute(vtbl(self.dev, 9));

            let mut desc = Tex2DDesc {
                w: w as u32,
                h: h as u32,
                mips: 1,
                array: 1,
                format: 87, // DXGI_FORMAT_B8G8R8A8_UNORM
                sample_count: 1,
                sample_quality: 0,
                usage: 0,
                bind: 0x20, // D3D11_BIND_RENDER_TARGET
                cpu: 0,
                misc: 0,
            };
            let mut tex = ptr::null_mut();
            if make_tex(self.dev, &desc, ptr::null(), &mut tex) < 0 {
                return Err("CreateTexture2D (RT) failed".into());
            }

            desc.usage = 3; // STAGING
            desc.bind = 0;
            desc.cpu = 0x20000; // READ
            let mut staging = ptr::null_mut();
            if make_tex(self.dev, &desc, ptr::null(), &mut staging) < 0 {
                release(&mut tex);
                return Err("CreateTexture2D (Staging) failed".into());
            }

            let mut rtv = ptr::null_mut();
            if make_rtv(self.dev, tex, ptr::null(), &mut rtv) < 0 {
                release(&mut tex);
                release(&mut staging);
                return Err("CreateRenderTargetView failed".into());
            }

            self.target = Some(RenderTarget {
                w,
                h,
                tex,
                rtv,
                staging,
            });
        }
        Ok(self.target.as_ref().unwrap())
    }

    /// Release GPU render target and staging textures (e.g. while hidden in fullscreen).
    pub fn release_targets(&mut self) {
        self.target = None;
    }

    /// Recreate D3D11 device and shaders after a GPU driver reset or sleep/wake transition.
    fn reset(&mut self) -> Result<(), String> {
        self.target = None;
        unsafe {
            release(&mut self.cb_u);
            release(&mut self.cb_p);
            release(&mut self.vs);
            release(&mut self.ps);
            release(&mut self.ctx);
            release(&mut self.dev);
        }
        self.init()
    }

    pub fn draw(&mut self, frame: &RigFrame, to: &mut Surface, scale: f32, ox: f32, oy: f32) -> Result<(), String> {
        if self.draw_once(frame, to, scale, ox, oy).is_ok() {
            return Ok(());
        }
        // Automatic device-lost recovery: recreate D3D11 device and retry once
        self.reset()?;
        self.draw_once(frame, to, scale, ox, oy)
    }

    fn draw_once(&mut self, frame: &RigFrame, to: &mut Surface, scale: f32, ox: f32, oy: f32) -> Result<(), String> {
        unsafe {
            let mut u = frame.u;
            let n = frame.prims.len().min(100);
            u.view.x = scale;
            u.view.y = to.h as f32;
            u.view.z = n as f32;
            u.head_c.x -= ox;
            u.head_c.y -= oy;

            let mut pr = [Prim::default(); 100];
            for (dst, src) in pr.iter_mut().zip(frame.prims.iter().take(n)) {
                let mut q = *src;
                q.a.x -= ox;
                q.a.y -= oy;
                q.b.x -= ox;
                q.b.y -= oy;
                q.sh.x -= ox;
                q.sh.y -= oy;
                q.sh.z -= ox;
                q.sh.w -= oy;
                *dst = q;
            }

            let target = self.ensure_target(to.w, to.h)?;
            let rtv = target.rtv;
            let tex = target.tex;
            let staging = target.staging;

            let update: extern "system" fn(*mut c_void, *mut c_void, u32, *const c_void, *const c_void, u32, u32) =
                std::mem::transmute(vtbl(self.ctx, 48));
            update(self.ctx, self.cb_u, 0, ptr::null(), &u as *const _ as *const c_void, 0, 0);
            update(self.ctx, self.cb_p, 0, ptr::null(), pr.as_ptr() as *const c_void, 0, 0);

            let cbs = [self.cb_u, self.cb_p];
            let vp = Viewport {
                x: 0.0,
                y: 0.0,
                w: to.w as f32,
                h: to.h as f32,
                min_d: 0.0,
                max_d: 1.0,
            };

            let om_set_rt: extern "system" fn(*mut c_void, u32, *const *mut c_void, *mut c_void) =
                std::mem::transmute(vtbl(self.ctx, 33));
            let rs_set_vp: extern "system" fn(*mut c_void, u32, *const Viewport) =
                std::mem::transmute(vtbl(self.ctx, 44));
            let ia_set_topo: extern "system" fn(*mut c_void, u32) = std::mem::transmute(vtbl(self.ctx, 24));
            let vs_set: extern "system" fn(*mut c_void, *mut c_void, *const c_void, u32) =
                std::mem::transmute(vtbl(self.ctx, 11));
            let ps_set: extern "system" fn(*mut c_void, *mut c_void, *const c_void, u32) =
                std::mem::transmute(vtbl(self.ctx, 9));
            let ps_set_cb: extern "system" fn(*mut c_void, u32, u32, *const *mut c_void) =
                std::mem::transmute(vtbl(self.ctx, 16));
            let draw_fn: extern "system" fn(*mut c_void, u32, u32) = std::mem::transmute(vtbl(self.ctx, 13));
            let copy_res: extern "system" fn(*mut c_void, *mut c_void, *mut c_void) =
                std::mem::transmute(vtbl(self.ctx, 47));
            let map_fn: extern "system" fn(*mut c_void, *mut c_void, u32, u32, u32, *mut MappedSubresource) -> HRESULT =
                std::mem::transmute(vtbl(self.ctx, 14));
            let unmap_fn: extern "system" fn(*mut c_void, *mut c_void, u32) =
                std::mem::transmute(vtbl(self.ctx, 15));

            om_set_rt(self.ctx, 1, &rtv, ptr::null_mut());
            rs_set_vp(self.ctx, 1, &vp);
            ia_set_topo(self.ctx, 4); // TRIANGLELIST
            vs_set(self.ctx, self.vs, ptr::null(), 0);
            ps_set(self.ctx, self.ps, ptr::null(), 0);
            ps_set_cb(self.ctx, 0, 2, cbs.as_ptr());
            draw_fn(self.ctx, 3, 0);
            copy_res(self.ctx, staging, tex);

            let mut mapped = MappedSubresource {
                data: ptr::null_mut(),
                row_pitch: 0,
                depth_pitch: 0,
            };
            if map_fn(self.ctx, staging, 0, 1, 0, &mut mapped) < 0 {
                return Err("Map staging texture failed".into());
            }
            let row_bytes = (to.w * 4) as usize;
            for y in 0..to.h as usize {
                ptr::copy_nonoverlapping(
                    mapped.data.add(y * mapped.row_pitch as usize),
                    to.bits.add(y * row_bytes),
                    row_bytes,
                );
            }
            unmap_fn(self.ctx, staging, 0);
            Ok(())
        }
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        self.target = None;
        unsafe {
            release(&mut self.cb_u);
            release(&mut self.cb_p);
            release(&mut self.vs);
            release(&mut self.ps);
            release(&mut self.ctx);
            release(&mut self.dev);
        }
    }
}
