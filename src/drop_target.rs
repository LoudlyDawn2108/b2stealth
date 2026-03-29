// OLE IDropTarget implementation for cross-application text drag-and-drop

use std::sync::{Arc, Mutex};

use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::*;
use windows_core::implement;

use crate::buffer::BufferStore;

#[implement(IDropTarget)]
pub struct DropTarget {
    buffer: Arc<Mutex<BufferStore>>,
    has_text: std::cell::Cell<bool>,
}

impl DropTarget {
    pub fn new(buffer: Arc<Mutex<BufferStore>>) -> Self {
        Self {
            buffer,
            has_text: std::cell::Cell::new(false),
        }
    }

    /// Check if the data object has text in the given clipboard format.
    fn query_text_format(data_obj: &IDataObject, cf: u16) -> bool {
        let fmt = FORMATETC {
            cfFormat: cf,
            ptd: std::ptr::null_mut(),
            dwAspect: DVASPECT_CONTENT.0,
            lindex: -1,
            tymed: TYMED_HGLOBAL.0 as u32,
        };
        // Safety: QueryGetData is a COM call on a valid IDataObject received from OLE.
        unsafe { data_obj.QueryGetData(&fmt) == S_OK }
    }

    /// Try to extract text from the data object, trying CF_UNICODETEXT first, then CF_TEXT.
    /// # Safety
    /// Calls OLE COM methods (GetData, GlobalLock, GlobalUnlock, ReleaseStgMedium)
    /// on a valid IDataObject pointer received from the OLE subsystem.
    unsafe fn extract_text(data_obj: &IDataObject) -> Option<String> {
        // Try CF_UNICODETEXT first
        if let Some(text) = Self::extract_unicode_text(data_obj) {
            return Some(text);
        }
        // Fallback to CF_TEXT (ANSI)
        Self::extract_ansi_text(data_obj)
    }

    unsafe fn extract_unicode_text(data_obj: &IDataObject) -> Option<String> {
        let fmt = FORMATETC {
            cfFormat: CF_UNICODETEXT.0,
            ptd: std::ptr::null_mut(),
            dwAspect: DVASPECT_CONTENT.0,
            lindex: -1,
            tymed: TYMED_HGLOBAL.0 as u32,
        };

        let mut medium = data_obj.GetData(&fmt).ok()?;
        let hglobal = medium.u.hGlobal;
        let ptr = GlobalLock(hglobal) as *const u16;
        if ptr.is_null() {
            ReleaseStgMedium(&mut medium);
            return None;
        }

        // Read until null terminator, decode as UTF-16
        let len = (0..).take_while(|&i| *ptr.add(i) != 0).count();
        let text = String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len));

        let _ = GlobalUnlock(hglobal);
        ReleaseStgMedium(&mut medium);

        Some(text)
    }

    unsafe fn extract_ansi_text(data_obj: &IDataObject) -> Option<String> {
        let fmt = FORMATETC {
            cfFormat: CF_TEXT.0,
            ptd: std::ptr::null_mut(),
            dwAspect: DVASPECT_CONTENT.0,
            lindex: -1,
            tymed: TYMED_HGLOBAL.0 as u32,
        };

        let mut medium = data_obj.GetData(&fmt).ok()?;
        let hglobal = medium.u.hGlobal;
        let ptr = GlobalLock(hglobal) as *const u8;
        if ptr.is_null() {
            ReleaseStgMedium(&mut medium);
            return None;
        }

        // Read until null terminator
        let len = (0..).take_while(|&i| *ptr.add(i) != 0).count();
        let bytes = std::slice::from_raw_parts(ptr, len);
        let text = String::from_utf8_lossy(bytes).to_string();

        let _ = GlobalUnlock(hglobal);
        ReleaseStgMedium(&mut medium);

        Some(text)
    }
}

impl IDropTarget_Impl for DropTarget_Impl {
    fn DragEnter(
        &self,
        pdataobj: Ref<IDataObject>,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        _pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> Result<()> {
        let has_text = if let Some(data_obj) = pdataobj.as_ref() {
            DropTarget::query_text_format(data_obj, CF_UNICODETEXT.0)
                || DropTarget::query_text_format(data_obj, CF_TEXT.0)
        } else {
            false
        };

        self.has_text.set(has_text);

        // Safety: pdweffect is a valid pointer provided by the OLE subsystem.
        unsafe {
            *pdweffect = if has_text {
                DROPEFFECT_COPY
            } else {
                DROPEFFECT_NONE
            };
        }

        Ok(())
    }

    fn DragOver(
        &self,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        _pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> Result<()> {
        // Safety: pdweffect is a valid pointer provided by the OLE subsystem.
        unsafe {
            *pdweffect = if self.has_text.get() {
                DROPEFFECT_COPY
            } else {
                DROPEFFECT_NONE
            };
        }
        Ok(())
    }

    fn DragLeave(&self) -> Result<()> {
        self.has_text.set(false);
        Ok(())
    }

    fn Drop(
        &self,
        pdataobj: Ref<IDataObject>,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        _pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> Result<()> {
        self.has_text.set(false);

        if let Some(data_obj) = pdataobj.as_ref() {
            // Safety: extract_text calls OLE COM methods on a valid data object.
            if let Some(text) = unsafe { DropTarget::extract_text(data_obj) } {
                let trimmed = text.trim().to_string();
                if !trimmed.is_empty() {
                    if let Ok(mut buf) = self.buffer.lock() {
                        buf.add(trimmed);
                    }
                }
            }
        }

            // Safety: pdweffect is a valid pointer provided by the OLE subsystem.
        unsafe {
            *pdweffect = DROPEFFECT_COPY;
        }

        Ok(())
    }
}

/// Register this window as an OLE drop target.
/// OleInitialize must have been called on this thread before calling this.
pub fn register_drop_target(hwnd: HWND, buffer: Arc<Mutex<BufferStore>>) -> Result<()> {
    let target = DropTarget::new(buffer);
    let target: IDropTarget = target.into();
    // Safety: RegisterDragDrop is called with a valid HWND and IDropTarget on the OLE STA thread.
    unsafe { RegisterDragDrop(hwnd, &target) }?;
    Ok(())
}

/// Unregister the OLE drop target for this window.
pub fn unregister_drop_target(hwnd: HWND) -> Result<()> {
    // Safety: RevokeDragDrop is called with a valid HWND on the OLE STA thread.
    unsafe { RevokeDragDrop(hwnd) }?;
    Ok(())
}
