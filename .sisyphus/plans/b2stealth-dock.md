# B2Stealth — Transparent Floating Dock for Windows 11

## TL;DR

Build a lightweight, transparent native Windows 11 dock app in Rust that accepts dragged text from any application, buffers it, and sends it to a configurable API.

**Deliverables:**
- Rust binary (`b2stealth.exe`) — transparent floating dock with per-pixel alpha
- Collapsed pill: [App Icon] [Drop Zone] [Badge Count] [Clear ×] [Quit ×] [Expand ▶]
- Expanded panel (~500×700): two tabs — "Buffer" (list of text entries) + "Response" (API response)
- OLE drag-drop accepting text from any Windows app (CF_UNICODETEXT / CF_TEXT)
- System tray icon with dock toggle
- API client trait/interface (implementation deferred)

**Estimated Effort:** Large (10 tasks, ~40-60 hours)
**Task Count:** 10

---

## Context

### Original Request
User wants a lightweight transparent Windows 11 native app with a collapsible dock. Users drag selected text from any application onto the dock to buffer it, then send all buffered text to an API. The expanded dock shows two tabs: buffered text entries and API response.

### Interview Summary
- **Framework**: `windows-rs` + Win32 + Direct2D (NOT egui/iced/slint — only `windows-rs` gives first-class OLE text drop from external apps)
- **Transparency**: Per-pixel alpha via `WS_EX_LAYERED` + `UpdateLayeredWindow` with `ID2D1DCRenderTarget`
- **Visual style**: Ultra-minimal ghost — mostly transparent, text/icons visible, background nearly invisible
- **Dock behavior**: Floating, freely draggable, minimize to pill strip
- **Buffer**: List of separate entries (add/view/delete individual items, no length limit)
- **API**: Trait/interface only — defer actual implementation
- **Tray**: Minimal — toggle dock visibility + tooltip
- **Position**: Default position each launch (center-right of primary monitor)
- **Expand/collapse**: Single window resize (pill ↔ panel)
- **DPI**: System DPI awareness (simpler, single monitor focus)
- **Test strategy**: Tests after implementation, architecture layered for testability

### Key Research Findings

**Rendering Pipeline (CRITICAL):**
- Must use `ID2D1DCRenderTarget` (NOT `ID2D1HwndRenderTarget`) for layered windows
- Pipeline: `CreateDIBSection` (32-bit BGRA premultiplied) → memory DC → `D2D1DCRenderTarget::BindDC()` → `BeginDraw/EndDraw` → `UpdateLayeredWindow(ULW_ALPHA)`
- Must NOT mix `SetLayeredWindowAttributes` and `UpdateLayeredWindow`

**OLE Drag-Drop:**
- `OleInitialize(NULL)` required (NOT `CoInitializeEx`) — `RegisterDragDrop` returns `E_OUTOFMEMORY` without it
- `#[implement(IDropTarget)]` pattern from windows-rs test suite
- Format fallback chain: `CF_UNICODETEXT` → `CF_TEXT`
- Read via `FORMATETC` + `STGMEDIUM` + `GlobalLock/GlobalUnlock`

**Window Styles:**
- `WS_POPUP | WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TOPMOST` — no taskbar entry, always-on-top, transparent
- `SetWindowPos(HWND_TOPMOST, ..., SWP_NOACTIVATE)` for non-intrusive topmost
- `ShowWindow(SW_SHOWNOACTIVATE)` to avoid focus stealing
- Alpha-based hit testing is automatic with `UpdateLayeredWindow` — pixels with alpha=0 are click-through

**System Tray:**
- `tray-icon` crate creates hidden HWND on same thread as message loop
- Must verify compatibility with `OleInitialize` (STA); fallback to manual `Shell_NotifyIconW`

### Metis Review — Gaps Addressed
1. ✅ Rendering pipeline corrected: `ID2D1DCRenderTarget` + memory DC (not HwndRenderTarget)
2. ✅ OLE format enumeration with fallback chain (not hard-coded CF_UNICODETEXT only)
3. ✅ Window resize on expand/collapse recreates DIB/DC/rebinds DCRenderTarget
4. ✅ Cleanup ordering: `RevokeDragDrop` → `DestroyWindow` → `OleUninitialize`
5. ✅ tray-icon STA compatibility check planned
6. ✅ D2D resource recreation on `D2DERR_RECREATE_TARGET`

---

## Work Objectives

### Core Objective
Create a production-quality transparent floating dock application for Windows 11 that enables cross-application text collection via OLE drag-and-drop.

### Concrete Deliverables
1. `b2stealth.exe` — single binary, no runtime dependencies beyond Windows 11
2. Transparent floating dock with collapsed pill and expanded panel states
3. OLE `IDropTarget` accepting text from any Windows application
4. Text buffer with add/delete/clear/send operations
5. Two-tab expanded view (Buffer list + API Response)
6. System tray icon with toggle
7. `ApiClient` trait ready for future API integration

### Definition of Done
- [ ] `cargo build --release` produces working binary
- [ ] `cargo test` — all tests pass
- [ ] `cargo clippy -- -D warnings` — zero warnings
- [ ] Binary runs on Windows 11, shows transparent pill dock
- [ ] Text dragged from Notepad/browser appears as buffer entries
- [ ] Expanded panel shows buffer list and switches between tabs
- [ ] Send button triggers mock API and shows response
- [ ] Tray icon toggles dock visibility
- [ ] Clean exit: tray icon removed, no resource leaks

### Must-Haves
- Per-pixel alpha transparency via layered window
- OLE `IDropTarget` with `CF_UNICODETEXT` + `CF_TEXT` fallback
- Always-on-top without focus stealing
- Freely draggable dock
- Buffer: add (via drop), delete individual, clear all, view list
- Two tabs in expanded view
- System tray icon with toggle
- No taskbar entry (`WS_EX_TOOLWINDOW`)
- Clean OLE/COM cleanup on exit

### Must-NOT-Haves (Guardrails)
- ❌ NO `ID2D1HwndRenderTarget` — use `ID2D1DCRenderTarget` only
- ❌ NO `CoInitializeEx` anywhere — `OleInitialize` handles COM init
- ❌ NO `SetLayeredWindowAttributes` — only `UpdateLayeredWindow`
- ❌ NO Mica/Acrylic/DWM backdrop APIs — conflicts with per-pixel alpha
- ❌ NO animation/spring physics for V1 — instant resize via `SetWindowPos`
- ❌ NO theme system — single hardcoded dark/transparent palette
- ❌ NO persistence — no saved position, buffer clears on exit
- ❌ NO rich text/HTML rendering — plain text only
- ❌ NO multiple windows/dialogs — single window with resize
- ❌ NO keyboard shortcuts/global hotkeys — mouse-only for V1
- ❌ NO actual HTTP client/API implementation — trait + mock only
- ❌ NO `as any`, `@ts-ignore`, empty `catch` blocks (N/A — Rust, but: no `unsafe` blocks without clear comments, no `unwrap()` in production paths)

---

## Verification Strategy

### Test Decision
**Tests after implementation** — architecture designed for testability with pure Rust modules separated from Win32 code.

### What Gets Tests
| Module | Type | Testability |
|--------|------|-------------|
| `buffer.rs` (BufferStore) | Unit tests | Pure Rust, full coverage |
| `api.rs` (ApiClient trait + mock) | Unit tests | Pure Rust, full coverage |
| `app.rs` (AppState + state machine) | Unit tests | Pure Rust, full coverage |
| `ui.rs` (layout calculations) | Unit tests | Pure Rust math, full coverage |
| `window.rs` (Win32 window) | Manual smoke test | Requires desktop session |
| `graphics.rs` (D2D + ULW pipeline) | Manual smoke test | Requires desktop session |
| `drop_target.rs` (OLE IDropTarget) | Manual smoke test | Requires desktop + drag source |
| `tray.rs` (System tray) | Manual smoke test | Requires desktop session |

### QA Policy
Every task includes:
1. `cargo build` exits 0 (compile check)
2. `cargo test` passes (regression check)
3. `cargo clippy -- -D warnings` clean (lint check)
4. `lsp_diagnostics` clean (type check)
5. Specific observable outcomes for Win32 components

---

## Atomic Commit Strategy

| Commit | Task | Message | Wave |
|--------|------|---------|------|
| 1 | Task 1 | `feat(scaffold): initialize b2stealth with windows-rs deps and module structure` | 1 |
| 2 | Task 2 | `feat(buffer): add BufferStore with add/remove/clear and tests` | 1 |
| 3 | Task 3 | `feat(api): define ApiClient trait with mock implementation and tests` | 1 |
| 4 | Task 4 | `feat(window): transparent layered window with D2D DCRenderTarget pipeline` | 2 |
| 5 | Task 5 | `feat(app): state machine for dock states with transition tests` | 2 |
| 6 | Task 6 | `feat(drop): OLE IDropTarget with format enumeration and buffer integration` | 3 |
| 7 | Task 7 | `feat(tray): system tray icon with dock visibility toggle` | 3 |
| 8 | Task 8 | `feat(ui): collapsed pill rendering with hit-test buttons` | 4 |
| 9 | Task 9 | `feat(ui): expanded panel with tabs, buffer list, and send button` | 4 |
| 10 | Task 10 | `feat(app): end-to-end integration, error handling, and cleanup` | 5 |

**Rules:**
- Each commit compiles (`cargo build`) and passes all tests (`cargo test`)
- No commit depends on a future commit's implementation
- Traits/stubs used for forward references
- Wave 1 tasks (1-3) can be committed in any order
- Subsequent waves follow dependency order

---

## TODOs

<!-- TASKS START -->

### Task 1: Project Scaffold & Build Configuration
**Wave:** 1 (no dependencies) | **Category:** `quick` | **Skills:** none
**Depends on:** nothing | **Blocks:** Tasks 4, 5, 6, 7, 8, 9, 10

**What to do:**
1. Run `cargo init --name b2stealth` in `D:\Code\b2stealth`
2. Configure `Cargo.toml`:
   - Set `edition = "2021"`
   - Add `[dependencies.windows]` with version `0.62` and features:
     ```
     "Win32_Graphics_Direct2D", "Win32_Graphics_Direct2D_Common",
     "Win32_Graphics_Dxgi_Common", "Win32_Graphics_Gdi",
     "Win32_System_Com", "Win32_System_Ole",
     "Win32_System_SystemServices", "Win32_System_Memory",
     "Win32_UI_Shell", "Win32_UI_WindowsAndMessaging",
     "Win32_Graphics_DirectWrite", "Win32_UI_Input_KeyboardAndMouse",
     "implement"
     ```
   - Add `tray-icon = "0.19"` dependency
   - Add `[profile.release]` with `opt-level = "s"`, `lto = true`, `strip = true`
3. Create source files with module declarations:
   - `src/main.rs` — `#![windows_subsystem = "windows"]`, mod declarations, minimal `main()` that calls `OleInitialize(None)` and prints "B2Stealth starting"
   - `src/window.rs` — empty module with `// Win32 window creation and message loop`
   - `src/graphics.rs` — empty module with `// Direct2D rendering pipeline`
   - `src/drop_target.rs` — empty module with `// OLE IDropTarget implementation`
   - `src/tray.rs` — empty module with `// System tray icon management`
   - `src/app.rs` — empty module with `// Application state machine`
   - `src/ui.rs` — empty module with `// UI layout and drawing`
   - `src/buffer.rs` — empty module with `// Text buffer storage`
   - `src/api.rs` — empty module with `// API client trait and implementations`
4. Create `.gitignore` with `/target`, `Cargo.lock` (optional — binary projects often track it), `*.pdb`
5. Initialize git: `git init && git add . && git commit -m "feat(scaffold): initialize b2stealth with windows-rs deps and module structure"`

**Must NOT do:**
- Do NOT add any GUI code, window creation, or rendering logic yet
- Do NOT add `CoInitializeEx` anywhere — only `OleInitialize`
- Do NOT add DWM/Mica/Acrylic APIs

**References:**
- No existing files — greenfield project
- `windows-rs` crate: https://crates.io/crates/windows
- `tray-icon` crate: https://crates.io/crates/tray-icon
- Windows features reference: https://microsoft.github.io/windows-docs-rs/

**Acceptance Criteria:**
- [ ] `cargo build` exits 0
- [ ] `cargo clippy -- -D warnings` — zero warnings
- [ ] `cargo test` exits 0 (no tests yet, but no compile errors)
- [ ] All 9 source files exist under `src/`
- [ ] `main.rs` contains `#![windows_subsystem = "windows"]`
- [ ] `Cargo.toml` lists all required `windows` features + `tray-icon`
- [ ] `.gitignore` exists
- [ ] Git repo initialized with initial commit

**QA Scenarios:**
- **Tool:** Bash
- **Steps:** `cargo build 2>&1` → exit code 0; `cargo clippy -- -D warnings 2>&1` → no warnings
- **Expected:** Clean compilation with all dependencies resolved
- **Evidence:** `.sisyphus/evidence/task-1-scaffold.txt`

**Commit:** YES | `feat(scaffold): initialize b2stealth with windows-rs deps and module structure`

---

### Task 2: Buffer Model with Tests
**Wave:** 1 (no dependencies) | **Category:** `quick` | **Skills:** none
**Depends on:** Task 1 (for compilation) | **Blocks:** Tasks 6, 8, 10

**What to do:**
1. In `src/buffer.rs`, implement `BufferStore`:
   ```rust
   pub struct BufferEntry {
       pub id: usize,
       pub text: String,
   }
   
   pub struct BufferStore {
       entries: Vec<BufferEntry>,
       next_id: usize,
   }
   
   impl BufferStore {
       pub fn new() -> Self
       pub fn add(&mut self, text: String) -> usize  // returns entry ID
       pub fn remove(&mut self, id: usize) -> Option<String>  // returns removed text
       pub fn clear(&mut self)
       pub fn entries(&self) -> &[BufferEntry]
       pub fn len(&self) -> usize
       pub fn is_empty(&self) -> bool
       pub fn get(&self, id: usize) -> Option<&BufferEntry>
   }
   ```
2. ID generation: simple incrementing counter (`next_id`), never reused within a session
3. No text length limit — accept any String
4. Write tests in `src/buffer.rs` using `#[cfg(test)] mod tests`:
   - `test_new_is_empty` — new store is empty, len=0
   - `test_add_single` — add returns id, len=1, entry text matches
   - `test_add_multiple` — add 3 entries, len=3, all accessible
   - `test_remove_existing` — remove returns Some(text), len decreases
   - `test_remove_nonexistent` — remove returns None, len unchanged
   - `test_remove_twice` — second remove of same id returns None
   - `test_clear` — clear sets len=0, is_empty=true
   - `test_clear_empty` — clear on empty store is no-op
   - `test_id_uniqueness` — add, remove, add again — new id differs from old
   - `test_get_existing` — get returns correct entry
   - `test_get_nonexistent` — get returns None
   - `test_entries_order` — entries returned in insertion order

**Must NOT do:**
- Do NOT add any Win32/COM dependencies to this module
- Do NOT add text length limits or truncation
- Do NOT add persistence/serialization

**References:**
- `src/buffer.rs` — the file to implement
- Standard Rust `Vec<T>` patterns

**Acceptance Criteria:**
- [ ] `cargo test buffer` — all 12 tests pass
- [ ] `cargo clippy -- -D warnings` — zero warnings
- [ ] `BufferStore` is `pub` and usable from other modules
- [ ] No `unsafe` code in this module
- [ ] No Win32/windows crate imports in this module

**QA Scenarios:**
- **Tool:** Bash
- **Steps:** `cargo test buffer -- --nocapture 2>&1`
- **Expected:** 12 tests pass, zero failures
- **Evidence:** `.sisyphus/evidence/task-2-buffer.txt`

**Commit:** YES | `feat(buffer): add BufferStore with add/remove/clear and tests`

---

### Task 3: API Trait & Mock Implementation with Tests
**Wave:** 1 (no dependencies) | **Category:** `quick` | **Skills:** none
**Depends on:** Task 1 (for compilation) | **Blocks:** Tasks 9, 10

**What to do:**
1. In `src/api.rs`, define the API trait and types:
   ```rust
   #[derive(Debug, Clone)]
   pub struct ApiResponse {
       pub text: String,
   }
   
   #[derive(Debug)]
   pub enum ApiError {
       NotImplemented,
       NetworkError(String),
       ParseError(String),
   }
   
   impl std::fmt::Display for ApiError { ... }
   impl std::error::Error for ApiError { ... }
   
   pub trait ApiClient {
       fn send(&self, entries: &[String]) -> Result<ApiResponse, ApiError>;
   }
   
   pub struct MockApiClient;
   
   impl ApiClient for MockApiClient {
       fn send(&self, entries: &[String]) -> Result<ApiResponse, ApiError> {
           // Concatenates all entries with newline separator
           // Returns as ApiResponse { text: concatenated }
       }
   }
   ```
2. `MockApiClient::send` concatenates entries with `"\n---\n"` separator, wraps in `ApiResponse`
3. Empty entries list returns `Ok(ApiResponse { text: String::new() })`
4. Write tests in `src/api.rs` using `#[cfg(test)] mod tests`:
   - `test_mock_send_empty` — send empty slice → Ok with empty text
   - `test_mock_send_single` — send one entry → Ok with that text
   - `test_mock_send_multiple` — send 3 entries → Ok with entries joined by `\n---\n`
   - `test_api_error_display` — ApiError variants format correctly
   - `test_api_response_clone` — ApiResponse is Clone-able

**Must NOT do:**
- Do NOT implement actual HTTP networking
- Do NOT add `reqwest`, `hyper`, or any HTTP crate
- Do NOT add async/await — keep synchronous for V1
- Do NOT add any Win32 dependencies

**References:**
- `src/api.rs` — the file to implement
- Standard Rust trait patterns

**Acceptance Criteria:**
- [ ] `cargo test api` — all 5 tests pass
- [ ] `cargo clippy -- -D warnings` — zero warnings
- [ ] `ApiClient` trait is `pub` and usable from other modules
- [ ] `MockApiClient` implements `ApiClient`
- [ ] No `unsafe` code, no Win32 imports, no HTTP crate dependencies

**QA Scenarios:**
- **Tool:** Bash
- **Steps:** `cargo test api -- --nocapture 2>&1`
- **Expected:** 5 tests pass, zero failures
- **Evidence:** `.sisyphus/evidence/task-3-api.txt`

**Commit:** YES | `feat(api): define ApiClient trait with mock implementation and tests`

---

### Task 4: Transparent Window & D2D Rendering Pipeline
**Wave:** 2 | **Category:** `deep` | **Skills:** none
**Depends on:** Task 1 | **Blocks:** Tasks 6, 7, 8, 9, 10

**What to do:**

This is the critical foundation task. It builds the entire rendering pipeline that all UI tasks depend on.

1. In `src/main.rs`:
   - Call `OleInitialize(None)` as the FIRST line (NOT `CoInitializeEx`)
   - Create the app window via `window::create_window()`
   - Enter message loop: `GetMessage` → `TranslateMessage` → `DispatchMessage`
   - On exit: `OleUninitialize()`

2. In `src/window.rs`, implement window creation:
   - Register window class with `RegisterClassExW`:
     - `lpfnWndProc`: custom `wnd_proc` function
     - `hCursor`: `LoadCursorW(IDC_ARROW)`
     - `hbrBackground`: null (we handle all painting)
     - NO `CS_OWNDC` or `CS_CLASSDC` (incompatible with layered)
   - Create window with `CreateWindowExW`:
     - Extended styles: `WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TOPMOST`
     - Styles: `WS_POPUP`
     - Initial size: 300×50 (collapsed pill)
     - Position: center-right of primary monitor (use `GetSystemMetrics(SM_CXSCREEN/SM_CYSCREEN)`)
   - Show with `ShowWindow(SW_SHOWNOACTIVATE)`
   - `WndProc` handles:
     - `WM_DESTROY` → `PostQuitMessage(0)`
     - `WM_LBUTTONDOWN` on drag area → `ReleaseCapture()` + `SendMessageW(WM_NCLBUTTONDOWN, HTCAPTION)` for free dragging
     - `WM_ERASEBKGND` → return 1 (prevent GDI background erase)

3. In `src/graphics.rs`, implement the rendering pipeline:
   ```rust
   pub struct Graphics {
       factory: ID2D1Factory,
       dwrite_factory: IDWriteFactory,
       render_target: Option<ID2D1DCRenderTarget>,
       memory_dc: CreatedHDC,  // from CreateCompatibleDC
       dib_section: HBITMAP,   // 32-bit BGRA premultiplied
       old_bitmap: HGDIOBJ,    // for SelectObject restore
       width: i32,
       height: i32,
   }
   ```
   - `Graphics::new(width, height)` →
     - `D2D1CreateFactory::<ID2D1Factory>(D2D1_FACTORY_TYPE_SINGLE_THREADED)`
     - `DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_SHARED)`
     - Call `create_dib_and_dc(width, height)` (see below)
   - `create_dib_and_dc(width, height)` →
     - `BITMAPINFO` with `biWidth=width`, `biHeight=-height` (top-down!), `biBitCount=32`, `biCompression=BI_RGB`
     - `CreateDIBSection(None, &bmi, DIB_RGB_COLORS, ...)` → get `HBITMAP`
     - `CreateCompatibleDC(None)` → get `CreatedHDC`
     - `SelectObject(dc, bitmap)` → save old object for cleanup
   - `create_render_target()` →
     - `D2D1_RENDER_TARGET_PROPERTIES` with `D2D1_RENDER_TARGET_TYPE_DEFAULT`, `D2D1_ALPHA_MODE_PREMULTIPLIED`
     - `factory.CreateDCRenderTarget(&props)` → get `ID2D1DCRenderTarget`
   - `render(hwnd, draw_fn: impl FnOnce(&ID2D1DCRenderTarget))` →
     - Recreate render target if `None` (lazy init / D2DERR_RECREATE_TARGET recovery)
     - `render_target.BindDC(memory_dc, &RECT { 0, 0, width, height })`
     - `BeginDraw()`
     - `Clear(D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 0.0 })` (fully transparent)
     - Call `draw_fn(&render_target)` — caller draws UI elements
     - `EndDraw()` — if returns `D2DERR_RECREATE_TARGET`, set render_target to None
     - `UpdateLayeredWindow` with:
       - `hdcSrc`: memory_dc
       - `pptSrc`: `POINT { x: 0, y: 0 }`
       - `psize`: `SIZE { cx: width, cy: height }`
       - `pblend`: `BLENDFUNCTION { SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA }`
       - `dwFlags`: `ULW_ALPHA`
   - `resize(new_width, new_height)` →
     - Deselect DIB from DC (`SelectObject(dc, old_bitmap)`)
     - Delete old DIB and DC
     - Recreate via `create_dib_and_dc(new_width, new_height)`
     - Invalidate render target (set to None for rebind)
   - Implement `Drop` for cleanup: `SelectObject` restore, `DeleteObject(dib)`, `DeleteDC(dc)`

4. Validation draw: In the `WndProc WM_PAINT` or initial render call, draw a semi-transparent rounded rectangle:
   - Create `ID2D1SolidColorBrush` with color `D2D1_COLOR_F { r: 0.12, g: 0.12, b: 0.12, a: 0.7 }` (dark, 70% alpha)
   - `FillRoundedRectangle` with 12px corner radius
   - This validates the entire pipeline: DIB → DC → D2D → ULW → transparent pixels on screen

**Must NOT do:**
- ❌ Do NOT use `ID2D1HwndRenderTarget` — it cannot produce per-pixel alpha with ULW
- ❌ Do NOT call `CoInitializeEx` — `OleInitialize` is required for drag-drop later
- ❌ Do NOT use `SetLayeredWindowAttributes` — only `UpdateLayeredWindow`
- ❌ Do NOT use `CS_OWNDC` or `CS_CLASSDC` window class styles
- ❌ Do NOT add DWM backdrop/Mica/Acrylic APIs
- ❌ Do NOT add any UI elements beyond the validation rectangle
- ❌ Do NOT add `WM_PAINT` with `BeginPaint/EndPaint` — layered windows don't receive `WM_PAINT` via GDI; trigger renders manually

**References:**
- `src/main.rs`, `src/window.rs`, `src/graphics.rs` — files to implement
- windows-rs D2D sample: https://github.com/microsoft/windows-rs/blob/main/crates/samples/windows/direct2d/src/main.rs
- windows-rs `#[implement]` drop_target test: https://github.com/microsoft/windows-rs/blob/main/crates/tests/libs/implement/tests/drop_target.rs
- Microsoft `UpdateLayeredWindow` docs: https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-updatelayeredwindow
- Microsoft `CreateDIBSection` docs: https://learn.microsoft.com/en-us/windows/win32/api/wingdi/nf-wingdi-createdibsection
- Microsoft `ID2D1DCRenderTarget` docs: https://learn.microsoft.com/en-us/windows/win32/api/d2d1/nn-d2d1-id2d1dcrendertarget
- Pipeline precedent (wezterm): https://github.com/wezterm/wezterm/blob/main/window/src/os/windows/window.rs

**Acceptance Criteria:**
- [ ] `cargo build --release` exits 0
- [ ] `cargo clippy -- -D warnings` — zero warnings
- [ ] `cargo test` — all existing tests still pass
- [ ] Running binary shows a semi-transparent dark rounded rectangle floating on screen
- [ ] Desktop wallpaper/other windows visible through the transparent areas
- [ ] Window stays on top of other windows (always-on-top)
- [ ] No taskbar entry appears for the window
- [ ] Window is draggable by clicking and dragging
- [ ] Closing the window (right-click title → close, or adding temp keyboard shortcut) exits cleanly
- [ ] No `CoInitializeEx` calls in codebase (verify with text search)
- [ ] No `ID2D1HwndRenderTarget` in codebase

**QA Scenarios:**
- **Tool:** Bash
- **Steps:** `cargo build --release 2>&1` → exit 0; run binary manually → observe transparent rectangle
- **Expected:** Semi-transparent dark rectangle visible on screen, desktop shows through transparent areas, window is always-on-top and draggable
- **Evidence:** `.sisyphus/evidence/task-4-window.txt`

**Commit:** YES | `feat(window): transparent layered window with D2D DCRenderTarget pipeline`

---

### Task 5: App State Machine with Tests
**Wave:** 2 | **Category:** `quick` | **Skills:** none
**Depends on:** Task 2 (BufferStore) | **Blocks:** Tasks 8, 9, 10

**What to do:**
1. In `src/app.rs`, define the state machine:
   ```rust
   #[derive(Debug, Clone, Copy, PartialEq)]
   pub enum Tab {
       Buffer,
       Response,
   }
   
   #[derive(Debug, Clone, Copy, PartialEq)]
   pub enum DockState {
       Collapsed,
       Expanded { active_tab: Tab },
   }
   
   #[derive(Debug, Clone, Copy, PartialEq)]
   pub enum SendState {
       Idle,
       Sending,
   }
   
   pub struct AppState {
       pub dock_state: DockState,
       pub send_state: SendState,
       pub buffer: BufferStore,
       pub last_response: Option<String>,
   }
   ```
2. Implement `AppState` methods:
   - `new() -> Self` — Collapsed, Idle, empty buffer, no response
   - `toggle_expand(&mut self)` — Collapsed → Expanded(Buffer) / Expanded → Collapsed
   - `collapse(&mut self)` — always sets Collapsed
   - `expand(&mut self)` — sets Expanded with last active tab (default Buffer)
   - `set_tab(&mut self, tab: Tab)` — only valid when Expanded
   - `start_send(&mut self) -> bool` — sets Sending if Idle and buffer non-empty, returns success
   - `complete_send(&mut self, result: Result<String, String>)` — sets Idle, stores response/error
   - `add_text(&mut self, text: String) -> usize` — delegates to buffer.add()
   - `remove_entry(&mut self, id: usize) -> Option<String>` — delegates to buffer.remove()
   - `clear_buffer(&mut self)` — delegates to buffer.clear()
   - `window_size(&self) -> (i32, i32)` — returns (300, 50) for Collapsed, (500, 700) for Expanded

3. Write tests in `src/app.rs` using `#[cfg(test)] mod tests`:
   - `test_initial_state` — new is Collapsed, Idle, empty buffer, no response
   - `test_toggle_expand_from_collapsed` — becomes Expanded(Buffer)
   - `test_toggle_expand_from_expanded` — becomes Collapsed
   - `test_collapse_when_expanded` — becomes Collapsed
   - `test_collapse_when_already_collapsed` — stays Collapsed (no-op)
   - `test_set_tab_when_expanded` — changes active tab
   - `test_set_tab_when_collapsed` — no-op or ignored
   - `test_start_send_with_entries` — returns true, state becomes Sending
   - `test_start_send_empty_buffer` — returns false, stays Idle
   - `test_start_send_while_sending` — returns false, stays Sending
   - `test_complete_send_success` — sets Idle, stores response text
   - `test_complete_send_error` — sets Idle, stores error message
   - `test_add_text` — delegates to buffer, entry appears
   - `test_remove_entry` — delegates to buffer, entry removed
   - `test_clear_buffer` — clears all entries
   - `test_window_size_collapsed` — returns (300, 50)
   - `test_window_size_expanded` — returns (500, 700)

**Must NOT do:**
- Do NOT add any Win32/COM code to this module
- Do NOT add rendering logic
- Do NOT add any `unsafe` code
- Do NOT add persistence/serialization

**References:**
- `src/app.rs` — the file to implement
- `src/buffer.rs` — imports `BufferStore` from Task 2

**Acceptance Criteria:**
- [ ] `cargo test app` — all 17 tests pass
- [ ] `cargo clippy -- -D warnings` — zero warnings
- [ ] `AppState` is `pub` and usable from other modules
- [ ] No `unsafe` code, no Win32 imports in this module
- [ ] State transitions are correct for all edge cases

**QA Scenarios:**
- **Tool:** Bash
- **Steps:** `cargo test app -- --nocapture 2>&1`
- **Expected:** 17 tests pass, zero failures
- **Evidence:** `.sisyphus/evidence/task-5-app.txt`

**Commit:** YES | `feat(app): state machine for dock states with transition tests`

---

### Task 6: OLE Drag-Drop Implementation
**Wave:** 3 | **Category:** `deep` | **Skills:** none
**Depends on:** Tasks 2, 4 | **Blocks:** Task 10

**What to do:**

Implement cross-application text drag-and-drop via OLE `IDropTarget`. This is the core differentiator of this app.

1. In `src/drop_target.rs`, implement the OLE drop target:
   ```rust
   use std::sync::{Arc, Mutex};
   use windows::core::*;
   use windows::Win32::System::Com::*;
   use windows::Win32::System::Ole::*;
   use windows::Win32::System::Memory::*;
   use windows::Win32::Foundation::*;
   
   #[implement(IDropTarget)]
   pub struct DropTarget {
       buffer: Arc<Mutex<BufferStore>>,
       has_text: std::cell::Cell<bool>,  // track if current drag has text
   }
   ```

2. Implement `IDropTarget_Impl` for `DropTarget`:
   - `DragEnter(pdataobj, grfkeystate, pt, pdweffect)`:
     - Check if data object has text: call `QueryGetData` with `CF_UNICODETEXT` format
     - If not, try `CF_TEXT`
     - `FORMATETC` structure: `cfFormat: CF_UNICODETEXT.0 as u16`, `dwAspect: DVASPECT_CONTENT.0 as u32`, `lindex: -1`, `ptd: null`, `tymed: TYMED_HGLOBAL.0 as u32`
     - If text available: set `has_text = true`, set `*pdweffect = DROPEFFECT_COPY`
     - If no text: set `has_text = false`, set `*pdweffect = DROPEFFECT_NONE`
     - Return `S_OK`
   - `DragOver(grfkeystate, pt, pdweffect)`:
     - If `has_text`: set `*pdweffect = DROPEFFECT_COPY`
     - Else: set `*pdweffect = DROPEFFECT_NONE`
     - Return `S_OK`
   - `DragLeave()`:
     - Set `has_text = false`
     - Return `S_OK`
   - `Drop(pdataobj, grfkeystate, pt, pdweffect)`:
     - Try `CF_UNICODETEXT` first, fallback to `CF_TEXT`:
       ```rust
       let fmt = FORMATETC {
           cfFormat: CF_UNICODETEXT.0 as u16,
           ptd: std::ptr::null_mut(),
           dwAspect: DVASPECT_CONTENT.0 as u32,
           lindex: -1,
           tymed: TYMED_HGLOBAL.0 as u32,
       };
       let medium = pdataobj.GetData(&fmt)?;
       let hglobal = medium.Anonymous.hGlobal;
       let ptr = GlobalLock(hglobal) as *const u16;
       // Read until null terminator, decode as UTF-16
       let len = (0..).take_while(|&i| *ptr.add(i) != 0).count();
       let text = String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len));
       GlobalUnlock(hglobal);
       ReleaseStgMedium(&mut medium);
       ```
     - Trim the text, skip if empty after trim
     - Add to buffer: `self.buffer.lock().unwrap().add(text.trim().to_string())`
     - Set `*pdweffect = DROPEFFECT_COPY`
     - Return `S_OK`

3. In `src/drop_target.rs`, add a public function:
   ```rust
   pub fn register_drop_target(hwnd: HWND, buffer: Arc<Mutex<BufferStore>>) -> Result<()> {
       let target = DropTarget {
           buffer,
           has_text: std::cell::Cell::new(false),
       };
       let target: IDropTarget = target.into();
       unsafe { RegisterDragDrop(hwnd, &target) }?;
       Ok(())
   }
   
   pub fn unregister_drop_target(hwnd: HWND) -> Result<()> {
       unsafe { RevokeDragDrop(hwnd) }?;
       Ok(())
   }
   ```

4. In `src/window.rs`, wire up:
   - After `CreateWindowExW`: call `register_drop_target(hwnd, buffer.clone())`
   - Before `DestroyWindow` (in `WM_DESTROY`): call `unregister_drop_target(hwnd)`

5. After a successful drop, trigger a re-render of the dock to update the badge count.

**Must NOT do:**
- ❌ Do NOT use `DragAcceptFiles` / `WM_DROPFILES` — those are for file drops only
- ❌ Do NOT hard-code only `CF_UNICODETEXT` without fallback to `CF_TEXT`
- ❌ Do NOT forget `GlobalUnlock` and `ReleaseStgMedium` after reading data
- ❌ Do NOT forget to call `RevokeDragDrop` before window destruction
- ❌ Do NOT skip `OleInitialize` check — it must already be called in `main()`

**References:**
- `src/drop_target.rs` — primary file
- `src/window.rs` — registration wiring
- `src/buffer.rs` — `BufferStore` (Task 2)
- windows-rs `#[implement(IDropTarget)]` test: https://github.com/microsoft/windows-rs/blob/main/crates/tests/libs/implement/tests/drop_target.rs (lines 37-71)
- Wry drag-drop registration: https://github.com/tauri-apps/wry/blob/main/src/webview2/drag_drop.rs (lines 65-141)
- Microsoft `RegisterDragDrop`: https://learn.microsoft.com/en-us/windows/win32/api/ole2/nf-ole2-registerdragdrop
- Microsoft `IDropTarget`: https://learn.microsoft.com/en-us/windows/win32/api/oleidl/nn-oleidl-idroptarget
- Microsoft clipboard formats: https://learn.microsoft.com/en-us/windows/win32/dataxchg/standard-clipboard-formats

**Acceptance Criteria:**
- [ ] `cargo build` exits 0
- [ ] `cargo clippy -- -D warnings` — zero warnings
- [ ] `cargo test` — all existing tests pass
- [ ] No `DragAcceptFiles` or `WM_DROPFILES` in codebase
- [ ] `RevokeDragDrop` called before window destroy
- [ ] Integration: Run binary → open Notepad → select text → drag onto dock window → text appears in buffer (verified via debug print to stderr)
- [ ] Integration: Drag a file (not text) onto dock → no crash, drop rejected gracefully (DROPEFFECT_NONE)

**QA Scenarios:**
- **Tool:** Bash + manual
- **Steps:** `cargo build 2>&1` → exit 0; run binary; drag text from Notepad → observe stderr output showing added entry
- **Expected:** Dragged text captured, debug output confirms buffer addition
- **Evidence:** `.sisyphus/evidence/task-6-drop.txt`

**Commit:** YES | `feat(drop): OLE IDropTarget with format enumeration and buffer integration`

---

### Task 7: System Tray Integration
**Wave:** 3 | **Category:** `unspecified-high` | **Skills:** none
**Depends on:** Task 4 | **Blocks:** Task 10

**What to do:**

Add a system tray icon with minimal toggle functionality.

1. In `src/tray.rs`, implement tray manager:
   ```rust
   pub struct TrayManager {
       tray_icon: tray_icon::TrayIcon,
   }
   ```

2. `TrayManager::new()` →
   - Load default icon: either embed a small icon, or use `tray_icon::Icon::from_rgba()` with a simple colored square
   - Create `TrayIconBuilder::new()`:
     - `.with_tooltip("B2Stealth")`
     - `.with_icon(icon)`
   - Build and store the `TrayIcon`

3. Handle tray events:
   - The `tray-icon` crate uses `TrayIconEvent::receiver()` which returns events on the same thread's message loop
   - In the message loop in `src/window.rs` or `src/main.rs`, after `DispatchMessage`, check `TrayIconEvent::receiver().try_recv()`:
     - On `TrayIconEvent::Click { .. }` (left click): toggle dock visibility
     - Toggle = `ShowWindow(hwnd, SW_SHOWNOACTIVATE)` / `ShowWindow(hwnd, SW_HIDE)`
     - Track visibility state in `AppState` or a simple `bool`

4. **Compatibility check with `OleInitialize`:**
   - `tray-icon` creates a hidden HWND internally on the same thread
   - `OleInitialize` initializes STA COM — this is compatible with window creation
   - If `tray-icon` internally calls `CoInitializeEx`, it may conflict. Test this:
     - If it works: use `tray-icon` as-is
     - If it fails: fall back to manual `Shell_NotifyIconW` implementation:
       ```rust
       // Manual fallback:
       // 1. Create NOTIFYICONDATAW { hWnd, uID, uFlags: NIF_MESSAGE|NIF_ICON|NIF_TIP, ... }
       // 2. Shell_NotifyIconW(NIM_ADD, &data)
       // 3. Handle uCallbackMessage in WndProc
       // 4. On cleanup: Shell_NotifyIconW(NIM_DELETE, &data)
       ```

5. On app exit: `TrayIcon` is automatically cleaned up on drop (or call `Shell_NotifyIconW(NIM_DELETE)` for manual path)

**Must NOT do:**
- ❌ Do NOT add context menu to tray icon — clear/quit are on the dock pill
- ❌ Do NOT add multiple tray icons
- ❌ Do NOT call `CoInitializeEx` in tray module

**References:**
- `src/tray.rs` — primary file
- `src/window.rs` / `src/main.rs` — event loop integration
- `tray-icon` crate: https://docs.rs/tray-icon/latest/tray_icon/
- `tray-icon` Windows impl: https://github.com/tauri-apps/tray-icon/blob/main/src/platform_impl/windows/mod.rs
- `nativeshell` tray example: https://github.com/nativeshell/nativeshell/blob/main/nativeshell/src/shell/platform/win32/status_item.rs (lines 81-88)
- Microsoft `Shell_NotifyIconW`: https://learn.microsoft.com/en-us/windows/win32/api/shellapi/nf-shellapi-shell_notifyiconw

**Acceptance Criteria:**
- [ ] `cargo build` exits 0
- [ ] `cargo clippy -- -D warnings` — zero warnings
- [ ] `cargo test` — all existing tests pass
- [ ] Integration: Run binary → tray icon appears in system tray notification area
- [ ] Integration: Hover over tray icon → tooltip shows "B2Stealth"
- [ ] Integration: Click tray icon → dock hides; click again → dock shows
- [ ] Integration: Exit app → tray icon removed (no ghost icon)
- [ ] No `CoInitializeEx` calls in tray module

**QA Scenarios:**
- **Tool:** Bash + manual
- **Steps:** `cargo build 2>&1` → exit 0; run binary; verify tray icon appears; click to toggle
- **Expected:** Tray icon with tooltip, left-click toggles dock visibility, clean removal on exit
- **Evidence:** `.sisyphus/evidence/task-7-tray.txt`

**Commit:** YES | `feat(tray): system tray icon with dock visibility toggle`

---

### Task 8: Collapsed Pill UI Rendering
**Wave:** 4 | **Category:** `visual-engineering` | **Skills:** `frontend-design`
**Depends on:** Tasks 4, 5 | **Blocks:** Task 10

**What to do:**

Render the collapsed pill dock with all interactive elements. This is the primary visible UI state.

1. In `src/ui.rs`, implement layout constants and collapsed pill drawing:
   ```rust
   // Layout constants (collapsed pill: 300x50)
   pub const PILL_WIDTH: i32 = 300;
   pub const PILL_HEIGHT: i32 = 50;
   pub const PILL_CORNER_RADIUS: f32 = 12.0;
   pub const PILL_PADDING: f32 = 8.0;
   pub const ICON_SIZE: f32 = 20.0;
   pub const BUTTON_SIZE: f32 = 24.0;
   pub const BADGE_RADIUS: f32 = 10.0;
   pub const ELEMENT_GAP: f32 = 6.0;
   
   // Colors (ultra-minimal ghost style)
   pub const BG_COLOR: D2D1_COLOR_F = D2D1_COLOR_F { r: 0.1, g: 0.1, b: 0.1, a: 0.5 };  // 50% opacity dark
   pub const TEXT_COLOR: D2D1_COLOR_F = D2D1_COLOR_F { r: 0.9, g: 0.9, b: 0.9, a: 0.85 };
   pub const ACCENT_COLOR: D2D1_COLOR_F = D2D1_COLOR_F { r: 0.3, g: 0.6, b: 1.0, a: 0.8 };
   pub const DROP_ZONE_BORDER: D2D1_COLOR_F = D2D1_COLOR_F { r: 0.5, g: 0.5, b: 0.5, a: 0.4 };
   pub const BUTTON_HOVER_COLOR: D2D1_COLOR_F = D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 0.15 };
   ```

2. Layout (horizontal, left-to-right within the pill):
   ```
   [8px pad] [Icon 20x20] [6px] [Drop Zone ~120x34] [6px] [Badge 20x20] [6px] [Clear 24x24] [6px] [Quit 24x24] [6px] [Expand 24x24] [8px pad]
   ```
   - **App Icon**: Small filled rounded square with accent color (placeholder)
   - **Drop Zone**: Dashed border rectangle with "Drop" text centered. Visual indicator for where to drop text
   - **Badge Count**: Small circle with entry count number (only visible when count > 0)
   - **Clear ×**: Small button with "×" text or cross icon, clears all buffer entries
   - **Quit ×**: Small button with power/close icon, exits the app
   - **Expand ▶**: Small button with "▶" or arrow, expands to panel view

3. Implement `draw_collapsed(rt: &ID2D1DCRenderTarget, dwrite: &IDWriteFactory, state: &AppState)`:
   - Create brushes for each color (cache if possible, or create per-frame for simplicity in V1)
   - Create `IDWriteTextFormat` for label text (~10pt), button text (~12pt), badge text (~8pt)
   - Draw background: `FillRoundedRectangle` with `BG_COLOR`
   - Draw each element at its calculated position
   - For dashed drop zone border: use `ID2D1StrokeStyle` with `D2D1_DASH_STYLE_DASH`
   - For badge: `FillEllipse` with accent color + white count text

4. Implement hit testing:
   ```rust
   #[derive(Debug, Clone, Copy, PartialEq)]
   pub enum CollapsedAction {
       Clear,
       Quit,
       Expand,
       DragHandle,  // areas not on a button = drag the window
   }
   
   pub fn hit_test_collapsed(x: f32, y: f32) -> CollapsedAction {
       // Check each button rect, return matching action
       // Default to DragHandle for non-button areas
   }
   ```

5. Wire into `src/window.rs` WndProc:
   - `WM_LBUTTONUP` → `hit_test_collapsed(x, y)` → dispatch action
   - `WM_LBUTTONDOWN` on `DragHandle` → `ReleaseCapture + SendMessage(WM_NCLBUTTONDOWN, HTCAPTION)` for dragging
   - After any state change, trigger re-render: call `graphics.render(hwnd, |rt| ui::draw_collapsed(rt, ...))`

6. Visual feedback: When buffer has entries, make the drop zone border brighter or show the badge prominently

**Must NOT do:**
- ❌ Do NOT add animation to the pill
- ❌ Do NOT add hover state tracking for V1 (keep it simple — just click actions)
- ❌ Do NOT render expanded panel UI in this task
- ❌ Do NOT add keyboard shortcuts
- ❌ Do NOT use GDI text rendering — use DirectWrite through D2D only

**References:**
- `src/ui.rs` — primary file (new content)
- `src/window.rs` — WndProc wiring
- `src/graphics.rs` — render pipeline from Task 4
- `src/app.rs` — AppState from Task 5
- Microsoft DirectWrite + D2D text: https://learn.microsoft.com/en-us/windows/win32/direct2d/how-to--draw-text
- Microsoft stroke styles: https://learn.microsoft.com/en-us/windows/win32/api/d2d1/nn-d2d1-id2d1strokestyle

**Acceptance Criteria:**
- [ ] `cargo build` exits 0
- [ ] `cargo clippy -- -D warnings` — zero warnings
- [ ] `cargo test` — all existing tests pass
- [ ] Visual: Pill shows semi-transparent rounded rectangle background
- [ ] Visual: All 5 elements visible (icon, drop zone, badge, clear, quit, expand)
- [ ] Visual: Badge only shows when buffer has entries
- [ ] Visual: Text is rendered via DirectWrite (crisp on screen)
- [ ] Interaction: Clicking Expand triggers state change (expand not yet rendered, just state)
- [ ] Interaction: Clicking Clear clears buffer (verified via badge disappearing)
- [ ] Interaction: Clicking Quit closes the app
- [ ] Interaction: Clicking and dragging on non-button area moves the window

**QA Scenarios:**
- **Tool:** Bash + manual
- **Steps:** `cargo build 2>&1` → exit 0; run binary → observe pill with all elements; click each button
- **Expected:** Pill renders with all elements, buttons respond to clicks, drag works
- **Evidence:** `.sisyphus/evidence/task-8-pill-ui.txt`

**Commit:** YES | `feat(ui): collapsed pill rendering with hit-test buttons`

---

### Task 9: Expanded Panel UI Rendering
**Wave:** 4 | **Category:** `visual-engineering` | **Skills:** `frontend-design`
**Depends on:** Tasks 4, 5, 3 | **Blocks:** Task 10

**What to do:**

Render the expanded panel with two tabs, buffer list, and send button.

1. In `src/ui.rs`, add expanded panel constants:
   ```rust
   pub const PANEL_WIDTH: i32 = 500;
   pub const PANEL_HEIGHT: i32 = 700;
   pub const TAB_BAR_HEIGHT: f32 = 40.0;
   pub const TAB_WIDTH: f32 = 100.0;
   pub const TAB_UNDERLINE_HEIGHT: f32 = 3.0;
   pub const ENTRY_HEIGHT: f32 = 48.0;
   pub const ENTRY_PADDING: f32 = 12.0;
   pub const SEND_BUTTON_HEIGHT: f32 = 44.0;
   pub const SEND_BUTTON_MARGIN: f32 = 12.0;
   pub const SCROLL_BAR_WIDTH: f32 = 6.0;
   pub const COLLAPSE_BUTTON_SIZE: f32 = 28.0;
   ```

2. Expanded panel layout (500×700):
   ```
   ┌────────────────────────────────┐
   │ [Buffer] [Response]    [◀] │  ← Tab bar (40px)
   ├────────────────────────────────┤
   │                                │
   │  Buffer tab:                   │  ← Scrollable content area
   │  ┌────────────────────────┐  │
   │  │ Entry 1 text...  [×] │  │  ← 48px per entry
   │  └────────────────────────┘  │
   │  ┌────────────────────────┐  │
   │  │ Entry 2 text...  [×] │  │
   │  └────────────────────────┘  │
   │  ...                            │
   │                                │
   ├────────────────────────────────┤
   │       [  Send to API  ]        │  ← Send button (44px)
   └────────────────────────────────┘
   ```

   Response tab:
   ```
   ┌────────────────────────────────┐
   │ [Buffer] [Response]    [◀] │
   ├────────────────────────────────┤
   │                                │
   │  API response text here...     │  ← Scrollable text area
   │  Multiple lines of response    │
   │  content displayed here.       │
   │                                │
   │  ("No response yet" if none)   │
   │                                │
   └────────────────────────────────┘
   ```

3. Implement `draw_expanded(rt: &ID2D1DCRenderTarget, dwrite: &IDWriteFactory, state: &AppState, scroll_offset: f32)`:
   - Draw background: full panel `FillRoundedRectangle` with `BG_COLOR`
   - Draw tab bar:
     - Two tab labels: "Buffer" and "Response"
     - Active tab gets accent-colored underline (3px)
     - Collapse button [◀] at top-right
   - Buffer tab content:
     - Iterate `state.buffer.entries()`, draw each as a card/row:
       - Text preview (single line, truncated with "..." if too long)
       - [×] delete button at right side of each entry
     - If buffer empty: centered "Drag text here to start" message
     - Scroll support: clip rendering to content area, offset by `scroll_offset`
   - Send button at bottom:
     - Accent-colored rounded rectangle with "Send to API" text
     - Disabled state (dimmed) when buffer empty or `SendState::Sending`
     - Show "Sending..." text during send
   - Response tab content:
     - Show `state.last_response` text, word-wrapped
     - If no response: show "No response yet" in dim text
     - Scroll support for long responses

4. Track scroll state:
   ```rust
   pub struct ScrollState {
       pub offset: f32,
       pub max_offset: f32,
   }
   ```
   - Update on `WM_MOUSEWHEEL` in WndProc: delta → adjust offset, clamp to 0..max
   - `max_offset = max(0, total_content_height - visible_area_height)`

5. Implement hit testing for expanded panel:
   ```rust
   #[derive(Debug, Clone, Copy, PartialEq)]
   pub enum ExpandedAction {
       SelectTab(Tab),
       DeleteEntry(usize),  // entry ID
       Send,
       Collapse,
       DragHandle,
   }
   
   pub fn hit_test_expanded(x: f32, y: f32, state: &AppState, scroll_offset: f32) -> ExpandedAction {
       // Check tab bar, entry delete buttons, send button, collapse button
       // Account for scroll offset when testing entry positions
   }
   ```

6. Wire expand/collapse window resize:
   - In `src/window.rs`, when `AppState` transitions to Expanded:
     - `graphics.resize(PANEL_WIDTH, PANEL_HEIGHT)`
     - `SetWindowPos(hwnd, None, x, y, PANEL_WIDTH, PANEL_HEIGHT, SWP_NOACTIVATE | SWP_NOZORDER)`
   - When transitions to Collapsed:
     - `graphics.resize(PILL_WIDTH, PILL_HEIGHT)`
     - `SetWindowPos(hwnd, None, x, y, PILL_WIDTH, PILL_HEIGHT, SWP_NOACTIVATE | SWP_NOZORDER)`
   - Maintain window position (top-left corner stays the same)

7. Conditional rendering in WndProc render trigger:
   ```rust
   graphics.render(hwnd, |rt| {
       match state.dock_state {
           DockState::Collapsed => ui::draw_collapsed(rt, dwrite, &state),
           DockState::Expanded { .. } => ui::draw_expanded(rt, dwrite, &state, scroll_offset),
       }
   });
   ```

**Must NOT do:**
- ❌ Do NOT add animation to expand/collapse transition
- ❌ Do NOT implement actual API sending (use mock from Task 3)
- ❌ Do NOT add rich text rendering or HTML parsing
- ❌ Do NOT add virtual scrolling / list virtualization
- ❌ Do NOT add text editing / selection in entries

**References:**
- `src/ui.rs` — primary file (extend from Task 8)
- `src/window.rs` — WndProc, resize wiring
- `src/graphics.rs` — `resize()` method from Task 4
- `src/app.rs` — AppState, DockState, Tab from Task 5
- `src/api.rs` — MockApiClient from Task 3
- Microsoft Direct2D text layout: https://learn.microsoft.com/en-us/windows/win32/directwrite/text-formatting-and-layout
- Microsoft D2D clipping: https://learn.microsoft.com/en-us/windows/win32/direct2d/direct2d-layers-overview

**Acceptance Criteria:**
- [ ] `cargo build` exits 0
- [ ] `cargo clippy -- -D warnings` — zero warnings
- [ ] `cargo test` — all existing tests pass
- [ ] Visual: Clicking Expand on pill → window resizes to 500×700
- [ ] Visual: Tab bar shows "Buffer" and "Response" with active tab underline
- [ ] Visual: Switching tabs changes content area
- [ ] Visual: Buffer entries show with text preview and delete button
- [ ] Visual: Send button visible, disabled when buffer empty
- [ ] Visual: Response tab shows "No response yet" initially
- [ ] Interaction: Click Collapse → window resizes back to pill
- [ ] Interaction: Click delete on entry → entry removed from list
- [ ] Interaction: Mouse wheel scrolls buffer list
- [ ] Interaction: Click tab to switch between Buffer/Response

**QA Scenarios:**
- **Tool:** Bash + manual
- **Steps:** `cargo build 2>&1` → exit 0; run binary → drop text → expand → verify tabs, entries, scroll, delete, collapse
- **Expected:** Full expanded UI functional with tab switching, scrolling, entry management
- **Evidence:** `.sisyphus/evidence/task-9-panel-ui.txt`

**Commit:** YES | `feat(ui): expanded panel with tabs, buffer list, and send button`

---

### Task 10: End-to-End Integration & Polish
**Wave:** 5 | **Category:** `deep` | **Skills:** none
**Depends on:** Tasks 6, 7, 8, 9 | **Blocks:** none

**What to do:**

Wire all components together for the complete end-to-end flow and add error handling.

1. **Wire the complete flow:**
   - Drag text from external app → `IDropTarget::Drop` → `BufferStore::add()` → trigger re-render → pill badge updates
   - Click Expand → resize window → render expanded panel with buffer entries
   - Click delete entry → remove from buffer → re-render
   - Click Send → `AppState::start_send()` → call `MockApiClient::send()` → `AppState::complete_send()` → switch to Response tab → re-render
   - Click Collapse → resize to pill → re-render
   - Click tray icon → toggle dock visibility
   - Click Clear → clear buffer → re-render
   - Click Quit → clean exit

2. **Send operation flow:**
   Since the API is synchronous (mock) and V1 doesn't need async:
   - On Send click: `state.start_send()` → re-render (shows "Sending...") → call `mock_client.send(entries)` → `state.complete_send(result)` → re-render
   - For V1, this blocks the UI briefly (acceptable with mock). Future: move to background thread.

3. **Drop target re-render integration:**
   - `DropTarget` needs to signal the window to re-render after adding text
   - Pattern: `DropTarget` stores `HWND`, after `buffer.add()`, calls `InvalidateRect(hwnd, None, false)` or `PostMessageW(hwnd, WM_APP + 1, 0, 0)` (custom message)
   - WndProc handles `WM_APP + 1` by triggering re-render

4. **Error handling:**
   - D2D `EndDraw` returns `D2DERR_RECREATE_TARGET` → set render_target to None, retry on next render
   - OLE drop errors → log to stderr, return `S_OK` (don't crash)
   - Tray icon creation failure → log warning, continue without tray (non-fatal)
   - All errors logged to stderr with `eprintln!`

5. **Cleanup on exit (RAII + Drop):**
   Implement proper cleanup ordering:
   ```rust
   // In WM_CLOSE or WM_DESTROY handler:
   // 1. RevokeDragDrop(hwnd)
   // 2. Drop TrayManager (NIM_DELETE)
   // 3. Drop Graphics (DC, DIB, D2D resources)
   // 4. DestroyWindow(hwnd)
   // 5. PostQuitMessage(0)
   // After message loop exits:
   // 6. OleUninitialize()
   ```
   - Consider wrapping in a struct that implements `Drop` for RAII
   - Ensure cleanup runs even on panic (use `std::panic::catch_unwind` at top level)

6. **Code quality pass:**
   - Run `cargo clippy -- -D warnings` and fix all issues
   - Add `// Safety:` comments for all `unsafe` blocks
   - Remove any `unwrap()` in non-test code — replace with proper error handling or `expect("reason")`
   - Remove any debug `eprintln!` that was only for testing (keep error logging)
   - Ensure no `CoInitializeEx` anywhere in codebase
   - Ensure no `ID2D1HwndRenderTarget` anywhere
   - Ensure no `SetLayeredWindowAttributes` anywhere

7. **Drop zone works in both states:**
   - Verify OLE drop works both when pill is collapsed AND when panel is expanded
   - Both states have the window hwnd with registered drop target, so it should work automatically

**Must NOT do:**
- ❌ Do NOT add actual HTTP API implementation
- ❌ Do NOT add persistence (saved state/position)
- ❌ Do NOT add animation
- ❌ Do NOT add keyboard shortcuts
- ❌ Do NOT add settings/configuration UI
- ❌ Do NOT add logging beyond stderr

**References:**
- ALL source files: `src/main.rs`, `src/window.rs`, `src/graphics.rs`, `src/drop_target.rs`, `src/tray.rs`, `src/app.rs`, `src/ui.rs`, `src/buffer.rs`, `src/api.rs`
- All previous task implementations

**Acceptance Criteria:**
- [ ] `cargo build --release` exits 0
- [ ] `cargo test` — all tests pass
- [ ] `cargo clippy -- -D warnings` — zero warnings
- [ ] No `unwrap()` in non-test code
- [ ] All `unsafe` blocks have `// Safety:` comments
- [ ] No `CoInitializeEx`, `ID2D1HwndRenderTarget`, `SetLayeredWindowAttributes` in codebase
- [ ] Full smoke test passes (see below)

**Full Smoke Test Sequence:**
1. `cargo build --release` → succeeds
2. Run `target/release/b2stealth.exe`
3. → Semi-transparent pill appears near center-right of screen
4. → System tray icon appears with "B2Stealth" tooltip
5. Open Notepad, type "Hello World", select text, drag onto pill
6. → Badge on pill shows "1"
7. Drag more text → badge shows "2"
8. Click Expand [▶] on pill
9. → Window resizes to panel, "Buffer" tab shows 2 entries
10. Click "Response" tab → shows "No response yet"
11. Click "Buffer" tab → back to entries
12. Click [×] on first entry → entry removed, 1 entry remains
13. Click "Send to API" → briefly shows "Sending...", switches to Response tab showing mock echo
14. Click Collapse [◀] → returns to pill, badge shows "1" (or 0 if send clears buffer — design choice)
15. Click tray icon → dock hides
16. Click tray icon again → dock shows
17. Click Clear [×] on pill → badge disappears
18. Click Quit → clean exit, tray icon removed
19. No crash, no ghost tray icon, no error output

**QA Scenarios:**
- **Tool:** Bash + manual
- **Steps:** Execute full 19-step smoke test sequence above
- **Expected:** All 19 steps pass without errors
- **Evidence:** `.sisyphus/evidence/task-10-integration.txt`

**Commit:** YES | `feat(app): end-to-end integration, error handling, and cleanup`

<!-- TASKS END -->

---

## Final Verification Checklist

After all tasks complete, verify:

- [ ] **Build**: `cargo build --release` exits 0
- [ ] **Tests**: `cargo test` — all pass
- [ ] **Lint**: `cargo clippy -- -D warnings` — zero warnings
- [ ] **No banned patterns**: No `CoInitializeEx`, no `ID2D1HwndRenderTarget`, no `SetLayeredWindowAttributes`, no `DwmSetWindowAttribute` for backdrop
- [ ] **Must-haves present**: All 9 must-have features implemented
- [ ] **Must-NOT-haves absent**: None of the 12 guardrails violated
- [ ] **Smoke test**: Full 12-step sequence from Task 10 passes
- [ ] **Clean exit**: No ghost tray icon, no resource leaks, `RevokeDragDrop` + `OleUninitialize` called
- [ ] **Scope fidelity**: No animation, no persistence, no theme system, no HTTP client, no rich text
