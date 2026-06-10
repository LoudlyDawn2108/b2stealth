// Direct2D rendering pipeline using DCRenderTarget + UpdateLayeredWindow

use std::ptr;
use windows::Win32::Foundation::{COLORREF, D2DERR_RECREATE_TARGET, HWND, POINT, RECT, SIZE};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1DCRenderTarget, ID2D1Factory, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_FEATURE_LEVEL_DEFAULT, D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_DEFAULT,
    D2D1_RENDER_TARGET_USAGE_NONE,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, DWRITE_FACTORY_TYPE_SHARED,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, AC_SRC_ALPHA,
    AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, HBITMAP, HDC,
    HGDIOBJ,
};
use windows::Win32::UI::WindowsAndMessaging::{UpdateLayeredWindow, ULW_ALPHA};

pub struct Graphics {
    factory: ID2D1Factory,
    pub dwrite_factory: IDWriteFactory,
    render_target: Option<ID2D1DCRenderTarget>,
    memory_dc: HDC,
    dib_section: HBITMAP,
    old_bitmap: HGDIOBJ,
    pub width: i32,
    pub height: i32,
}

impl Graphics {
    pub fn new(width: i32, height: i32) -> windows::core::Result<Self> {
        // Safety: D2D1CreateFactory is called once at startup for a single-threaded factory.
        let factory: ID2D1Factory =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)? };

        // Safety: DWriteCreateFactory is called once at startup for a shared factory.
        let dwrite_factory: IDWriteFactory =
            unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? };

        let (memory_dc, dib_section, old_bitmap) = create_dib_and_dc(width, height)?;

        Ok(Graphics {
            factory,
            dwrite_factory,
            render_target: None,
            memory_dc,
            dib_section,
            old_bitmap,
            width,
            height,
        })
    }

    fn create_render_target(&mut self) -> windows::core::Result<()> {
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 0.0,
            dpiY: 0.0,
            usage: D2D1_RENDER_TARGET_USAGE_NONE,
            minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
        };

        // Safety: CreateDCRenderTarget creates a D2D render target bound to a device context.
        let target = unsafe { self.factory.CreateDCRenderTarget(&props)? };
        self.render_target = Some(target);
        Ok(())
    }

    pub fn render(
        &mut self,
        hwnd: HWND,
        draw_fn: impl FnOnce(&ID2D1DCRenderTarget),
    ) -> windows::core::Result<()> {
        // Lazy init / D2DERR_RECREATE_TARGET recovery
        if self.render_target.is_none() {
            self.create_render_target()?;
        }

        let target = self
            .render_target
            .as_ref()
            .expect("render target should exist after create");

        // Safety: D2D BindDC, BeginDraw, EndDraw, and Win32 UpdateLayeredWindow calls.
        // All are on the main STA thread; render target and memory DC are valid.
        unsafe {
            let bind_rect = RECT {
                left: 0,
                top: 0,
                right: self.width,
                bottom: self.height,
            };

            target.BindDC(self.memory_dc, &bind_rect)?;

            target.BeginDraw();

            // Clear to fully transparent
            target.Clear(Some(&D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }));

            // Caller draws UI elements
            draw_fn(target);

            // EndDraw — handle D2DERR_RECREATE_TARGET
            let result = target.EndDraw(None, None);
            if let Err(e) = result {
                if e.code() == D2DERR_RECREATE_TARGET {
                    self.render_target = None;
                    // Will be recreated on next render call
                } else {
                    return Err(e);
                }
            }

            // UpdateLayeredWindow with ULW_ALPHA for per-pixel alpha
            let pt_src = POINT { x: 0, y: 0 };
            let size = SIZE {
                cx: self.width,
                cy: self.height,
            };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };

            UpdateLayeredWindow(
                hwnd,
                None, // hdcDst (screen DC, None = default)
                None, // pptDst (keep current position)
                Some(&size as *const SIZE),
                Some(self.memory_dc),
                Some(&pt_src as *const POINT),
                COLORREF(0),
                Some(&blend as *const BLENDFUNCTION),
                ULW_ALPHA,
            )?;
        }

        Ok(())
    }

    pub fn resize(&mut self, new_width: i32, new_height: i32) -> windows::core::Result<()> {
        // Safety: Releasing old GDI objects before creating new ones. DC and DIB are valid.
        unsafe {
            // Deselect DIB from DC (restore old bitmap)
            SelectObject(self.memory_dc, self.old_bitmap);
            // Delete old DIB and DC
            let _ = DeleteObject(self.dib_section.into());
            let _ = DeleteDC(self.memory_dc);
        }

        // Recreate with new dimensions
        let (memory_dc, dib_section, old_bitmap) = create_dib_and_dc(new_width, new_height)?;
        self.memory_dc = memory_dc;
        self.dib_section = dib_section;
        self.old_bitmap = old_bitmap;
        self.width = new_width;
        self.height = new_height;

        // Invalidate render target (will be recreated and rebound on next render)
        self.render_target = None;

        Ok(())
    }
}

impl Drop for Graphics {
    fn drop(&mut self) {
        // Safety: Releasing GDI objects in Drop. DC and DIB are valid and owned by this struct.
        unsafe {
            // Restore old bitmap before deleting DC
            SelectObject(self.memory_dc, self.old_bitmap);
            let _ = DeleteObject(self.dib_section.into());
            let _ = DeleteDC(self.memory_dc);
        }
    }
}

fn create_dib_and_dc(width: i32, height: i32) -> windows::core::Result<(HDC, HBITMAP, HGDIOBJ)> {
    // Safety: Creating GDI DIB section and compatible DC for off-screen rendering.
    unsafe {
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height, // top-down DIB (negative = top-down)
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut ppv_bits: *mut std::ffi::c_void = ptr::null_mut();
        let dib = CreateDIBSection(
            None, // compatible with screen
            &bmi,
            DIB_RGB_COLORS,
            &mut ppv_bits,
            None,
            0,
        )?;

        let dc = CreateCompatibleDC(None);
        if dc.is_invalid() {
            return Err(windows::core::Error::from_thread());
        }
        let old = SelectObject(dc, dib.into());

        Ok((dc, dib, old))
    }
}
