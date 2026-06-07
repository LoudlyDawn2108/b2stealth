use std::ffi::c_void;
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;

use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GdiFlush, GetDC,
    ReleaseDC, SelectObject, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    BLENDFUNCTION, DIB_RGB_COLORS, HDC, HGDIOBJ, SRCCOPY,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetSystemMetrics, GetWindowLongPtrW,
    LoadCursorW, PostMessageW, RegisterClassExW, SetWindowLongPtrW, ShowWindow,
    UpdateLayeredWindow, CS_HREDRAW, CS_VREDRAW, GWLP_USERDATA, IDC_CROSS, SM_CXVIRTUALSCREEN,
    SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SW_HIDE, SW_SHOWNOACTIVATE,
    ULW_ALPHA, WM_CAPTURECHANGED, WM_DESTROY, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE,
    WM_MOUSEMOVE, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_POPUP,
};

#[derive(Debug, Clone, Copy)]
struct ScreenRect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl ScreenRect {
    fn width(self) -> i32 {
        self.right - self.left
    }

    fn height(self) -> i32 {
        self.bottom - self.top
    }
}

pub struct OcrResult {
    pub result: Result<String, String>,
}

struct OverlayState {
    main_hwnd: HWND,
    virtual_left: i32,
    virtual_top: i32,
    width: i32,
    height: i32,
    start: Option<POINT>,
    current: Option<POINT>,
    selecting: bool,
    completed: bool,
}

pub fn start(main_hwnd: HWND) -> windows::core::Result<()> {
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let class_name = w!("B2StealthOcrOverlayClass");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(overlay_wnd_proc),
            hInstance: instance.into(),
            hCursor: LoadCursorW(None, IDC_CROSS)?,
            hbrBackground: Default::default(),
            lpszClassName: class_name,
            ..Default::default()
        };
        RegisterClassExW(&wc);

        let virtual_left = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let virtual_top = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let width = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let height = GetSystemMetrics(SM_CYVIRTUALSCREEN);

        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class_name,
            w!("B2Stealth OCR Selection"),
            WS_POPUP,
            virtual_left,
            virtual_top,
            width,
            height,
            None,
            None,
            Some(instance.into()),
            None,
        )?;

        let state = Box::new(OverlayState {
            main_hwnd,
            virtual_left,
            virtual_top,
            width,
            height,
            start: None,
            current: None,
            selecting: false,
            completed: false,
        });
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(state) as isize);
        if let Err(error) = render_overlay(hwnd) {
            let _ = DestroyWindow(hwnd);
            return Err(error);
        }
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        Ok(())
    }
}

extern "system" fn overlay_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
        overlay_wnd_proc_inner(hwnd, msg, wparam, lparam)
    }));
    match result {
        Ok(value) => value,
        Err(_) => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

unsafe fn overlay_wnd_proc_inner(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => LRESULT(3),
        WM_LBUTTONDOWN => {
            if let Some(state) = overlay_state_mut(hwnd) {
                let point = POINT {
                    x: lparam_x(lparam),
                    y: lparam_y(lparam),
                };
                state.start = Some(point);
                state.current = Some(point);
                state.selecting = true;
                let _ = SetCapture(hwnd);
                let _ = render_overlay(hwnd);
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            if let Some(state) = overlay_state_mut(hwnd) {
                if state.selecting {
                    state.current = Some(POINT {
                        x: lparam_x(lparam),
                        y: lparam_y(lparam),
                    });
                    let _ = render_overlay(hwnd);
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            if let Some(state) = overlay_state_mut(hwnd) {
                if state.selecting {
                    state.current = Some(POINT {
                        x: lparam_x(lparam),
                        y: lparam_y(lparam),
                    });
                    state.selecting = false;
                    let _ = ReleaseCapture();

                    if let Some(rect) = selected_screen_rect(state) {
                        state.completed = true;
                        let main_hwnd = state.main_hwnd;
                        let _ = PostMessageW(
                            Some(main_hwnd),
                            crate::window::WM_APP_OCR_RUNNING,
                            WPARAM(0),
                            LPARAM(0),
                        );
                        let _ = ShowWindow(hwnd, SW_HIDE);
                        spawn_ocr_worker(main_hwnd, rect);
                        let _ = DestroyWindow(hwnd);
                    } else {
                        state.completed = true;
                        let main_hwnd = state.main_hwnd;
                        let _ = PostMessageW(
                            Some(main_hwnd),
                            crate::window::WM_APP_OCR_CANCELLED,
                            WPARAM(0),
                            LPARAM(0),
                        );
                        let _ = DestroyWindow(hwnd);
                    }
                }
            }
            LRESULT(0)
        }
        WM_CAPTURECHANGED => {
            if let Some(state) = overlay_state_mut(hwnd) {
                if state.selecting {
                    state.completed = true;
                    let _ = PostMessageW(
                        Some(state.main_hwnd),
                        crate::window::WM_APP_OCR_CANCELLED,
                        WPARAM(0),
                        LPARAM(0),
                    );
                    let _ = DestroyWindow(hwnd);
                }
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
            if ptr != 0 {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                let state = Box::from_raw(ptr as *mut OverlayState);
                if !state.completed {
                    let _ = PostMessageW(
                        Some(state.main_hwnd),
                        crate::window::WM_APP_OCR_CANCELLED,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn overlay_state_mut(hwnd: HWND) -> Option<&'static mut OverlayState> {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
    if ptr == 0 {
        None
    } else {
        Some(&mut *(ptr as *mut OverlayState))
    }
}

fn selected_screen_rect(state: &OverlayState) -> Option<ScreenRect> {
    let start = state.start?;
    let current = state.current?;
    let left = start.x.min(current.x) + state.virtual_left;
    let top = start.y.min(current.y) + state.virtual_top;
    let right = start.x.max(current.x) + state.virtual_left;
    let bottom = start.y.max(current.y) + state.virtual_top;
    let rect = ScreenRect {
        left,
        top,
        right,
        bottom,
    };
    if rect.width() >= 3 && rect.height() >= 3 {
        Some(rect)
    } else {
        None
    }
}

unsafe fn render_overlay(hwnd: HWND) -> windows::core::Result<()> {
    let Some(state) = overlay_state_mut(hwnd) else {
        return Ok(());
    };
    let width = state.width.max(1);
    let height = state.height.max(1);
    let mut pixels = vec![0_u8; (width * height * 4) as usize];

    for chunk in pixels.chunks_exact_mut(4) {
        set_bgra(chunk, 0, 0, 0, 1);
    }

    if let (Some(start), Some(current)) = (state.start, state.current) {
        draw_selection(&mut pixels, width, height, start, current);
    }

    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };

    let mut bits: *mut c_void = std::ptr::null_mut();
    let dib = CreateDIBSection(None, &bmi, DIB_RGB_COLORS, &mut bits, None, 0)?;
    std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits as *mut u8, pixels.len());

    let dc = CreateCompatibleDC(None);
    if dc.is_invalid() {
        let _ = DeleteObject(dib.into());
        return Err(windows::core::Error::from_thread());
    }
    let old = SelectObject(dc, dib.into());

    let pt_dst = POINT {
        x: state.virtual_left,
        y: state.virtual_top,
    };
    let pt_src = POINT { x: 0, y: 0 };
    let size = SIZE {
        cx: width,
        cy: height,
    };
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };

    let result = UpdateLayeredWindow(
        hwnd,
        None,
        Some(&pt_dst),
        Some(&size),
        Some(dc),
        Some(&pt_src),
        COLORREF(0),
        Some(&blend),
        ULW_ALPHA,
    );

    SelectObject(dc, old);
    let _ = DeleteObject(dib.into());
    let _ = DeleteDC(dc);
    result
}

fn draw_selection(pixels: &mut [u8], width: i32, height: i32, start: POINT, current: POINT) {
    let left = start.x.min(current.x).clamp(0, width - 1);
    let top = start.y.min(current.y).clamp(0, height - 1);
    let right = start.x.max(current.x).clamp(0, width - 1);
    let bottom = start.y.max(current.y).clamp(0, height - 1);
    if right <= left || bottom <= top {
        return;
    }

    for y in top..=bottom {
        for x in left..=right {
            let idx = ((y * width + x) * 4) as usize;
            if x == left || x == right || y == top || y == bottom {
                set_bgra(&mut pixels[idx..idx + 4], 38, 180, 220, 120);
            } else {
                set_bgra(&mut pixels[idx..idx + 4], 38, 180, 220, 34);
            }
        }
    }
}

fn set_bgra(pixel: &mut [u8], r: u8, g: u8, b: u8, a: u8) {
    pixel[0] = premultiply(b, a);
    pixel[1] = premultiply(g, a);
    pixel[2] = premultiply(r, a);
    pixel[3] = a;
}

fn premultiply(value: u8, alpha: u8) -> u8 {
    ((value as u16 * alpha as u16 + 127) / 255) as u8
}

fn spawn_ocr_worker(main_hwnd: HWND, rect: ScreenRect) {
    let hwnd_value = main_hwnd.0 as isize;
    thread::spawn(move || {
        let result = run_ocr(rect);
        let boxed = Box::new(OcrResult { result });
        let hwnd = HWND(hwnd_value as *mut c_void);
        unsafe {
            let raw = Box::into_raw(boxed);
            if PostMessageW(
                Some(hwnd),
                crate::window::WM_APP_OCR_COMPLETE,
                WPARAM(0),
                LPARAM(raw as isize),
            )
            .is_err()
            {
                drop(Box::from_raw(raw));
            }
        }
    });
}

fn run_ocr(rect: ScreenRect) -> Result<String, String> {
    let bmp = capture_rect_to_bmp_bytes(rect)?;
    run_tesseract(&bmp)
}

fn run_tesseract(bmp: &[u8]) -> Result<String, String> {
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    let tesseract = resolve_tesseract_path()?;

    let mut child = Command::new(tesseract)
        .arg("stdin")
        .arg("stdout")
        .arg("-l")
        .arg("eng+vie")
        .arg("--oem")
        .arg("1")
        .arg("--psm")
        .arg("6")
        .arg("-c")
        .arg("preserve_interword_spaces=1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|error| format!("failed to start tesseract: {error}"))?;

    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| "failed to open tesseract stdin".to_string())?;
    stdin
        .write_all(bmp)
        .map_err(|error| format!("failed to send screenshot to tesseract: {error}"))?;
    drop(stdin);

    let output = child
        .wait_with_output()
        .map_err(|error| format!("failed to wait for tesseract: {error}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("tesseract exited with status {}", output.status)
        } else {
            stderr
        });
    }

    Ok(String::from_utf8_lossy(&output.stdout)
        .trim_end_matches(['\r', '\n'])
        .to_string())
}

fn resolve_tesseract_path() -> Result<PathBuf, String> {
    if let Ok(configured) = std::env::var("B2STEALTH_TESSERACT_PATH") {
        let path = PathBuf::from(configured);
        if path.is_absolute() && path.is_file() {
            return Ok(path);
        }
        return Err(format!(
            "B2STEALTH_TESSERACT_PATH must point to an absolute file path: {}",
            path.display()
        ));
    }

    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(dir) = exe_path.parent() {
            let side_by_side = dir.join("tesseract.exe");
            if side_by_side.is_file() {
                return Ok(side_by_side);
            }
        }
    }

    for env_var in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Ok(root) = std::env::var(env_var) {
            let candidate = PathBuf::from(root)
                .join("Tesseract-OCR")
                .join("tesseract.exe");
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }

    Err(
        "tesseract.exe not found; set B2STEALTH_TESSERACT_PATH or place tesseract.exe next to the app".to_string(),
    )
}

fn capture_rect_to_bmp_bytes(rect: ScreenRect) -> Result<Vec<u8>, String> {
    let width = rect.width();
    let height = rect.height();
    if width <= 0 || height <= 0 {
        return Err("OCR selection rectangle is empty".to_string());
    }

    unsafe {
        let screen_dc = GetDC(None);
        if screen_dc.is_invalid() {
            return Err("failed to get screen device context".to_string());
        }

        let result = capture_with_dc(screen_dc, rect, width, height);
        let _ = ReleaseDC(None, screen_dc);
        result
    }
}

unsafe fn capture_with_dc(
    screen_dc: HDC,
    rect: ScreenRect,
    width: i32,
    height: i32,
) -> Result<Vec<u8>, String> {
    let memory_dc = CreateCompatibleDC(Some(screen_dc));
    if memory_dc.is_invalid() {
        return Err("failed to create capture device context".to_string());
    }

    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits: *mut c_void = std::ptr::null_mut();
    let dib = match CreateDIBSection(Some(screen_dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
        Ok(dib) => dib,
        Err(error) => {
            let _ = DeleteDC(memory_dc);
            return Err(format!("failed to create capture bitmap: {error}"));
        }
    };
    if bits.is_null() {
        let _ = DeleteObject(dib.into());
        let _ = DeleteDC(memory_dc);
        return Err("failed to map capture bitmap pixels".to_string());
    }

    let old_bitmap: HGDIOBJ = SelectObject(memory_dc, dib.into());
    let blit_result = BitBlt(
        memory_dc,
        0,
        0,
        width,
        height,
        Some(screen_dc),
        rect.left,
        rect.top,
        SRCCOPY,
    );

    let result = if blit_result.is_ok() {
        let _ = GdiFlush();
        let pixel_len = (width * height * 4) as usize;
        let pixels = std::slice::from_raw_parts(bits as *const u8, pixel_len);
        Ok(write_bmp_bytes(width, height, pixels))
    } else {
        Err("failed to copy selected screen region".to_string())
    };

    SelectObject(memory_dc, old_bitmap);
    let _ = DeleteObject(dib.into());
    let _ = DeleteDC(memory_dc);
    result
}

fn write_bmp_bytes(width: i32, height: i32, pixels: &[u8]) -> Vec<u8> {
    let pixel_bytes = pixels.len() as u32;
    let file_size = 14 + 40 + pixel_bytes;
    let mut bmp = Vec::with_capacity(file_size as usize);

    bmp.extend_from_slice(b"BM");
    bmp.extend_from_slice(&file_size.to_le_bytes());
    bmp.extend_from_slice(&0_u16.to_le_bytes());
    bmp.extend_from_slice(&0_u16.to_le_bytes());
    bmp.extend_from_slice(&54_u32.to_le_bytes());

    bmp.extend_from_slice(&40_u32.to_le_bytes());
    bmp.extend_from_slice(&width.to_le_bytes());
    bmp.extend_from_slice(&(-height).to_le_bytes());
    bmp.extend_from_slice(&1_u16.to_le_bytes());
    bmp.extend_from_slice(&32_u16.to_le_bytes());
    bmp.extend_from_slice(&0_u32.to_le_bytes());
    bmp.extend_from_slice(&pixel_bytes.to_le_bytes());
    bmp.extend_from_slice(&0_i32.to_le_bytes());
    bmp.extend_from_slice(&0_i32.to_le_bytes());
    bmp.extend_from_slice(&0_u32.to_le_bytes());
    bmp.extend_from_slice(&0_u32.to_le_bytes());
    bmp.extend_from_slice(pixels);
    bmp
}

fn lparam_x(lparam: LPARAM) -> i32 {
    (lparam.0 & 0xFFFF) as u16 as i16 as i32
}

fn lparam_y(lparam: LPARAM) -> i32 {
    ((lparam.0 >> 16) & 0xFFFF) as u16 as i16 as i32
}
