use std::cell::{Cell, RefCell};
use std::ptr::{null, null_mut};
use std::rc::Rc;

use raw_window_handle::RawWindowHandle;
use syrup_audio_processors_headless::{EditorBounds, EditorWindow, ParamStore};
use syrup_events::contain;
use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{COLOR_BTNFACE, CreateFontIndirectW, DeleteObject, HFONT};
use windows_sys::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
    GetModuleHandleExW,
};
use windows_sys::Win32::UI::Controls::{
    ICC_BAR_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx, SetScrollInfo, SetScrollPos,
    TB_ENDTRACK, TB_THUMBTRACK, TBM_SETPAGESIZE, TBM_SETPOS, TBM_SETRANGEMAX, TBS_HORZ,
    TBS_NOTICKS, TRACKBAR_CLASSW,
};
use windows_sys::Win32::UI::HiDpi::{GetDpiForWindow, SystemParametersInfoForDpi};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::{PCWSTR, w};

use crate::bridge::Bridge;

const CLASS: PCWSTR = w!("SyrupPlainControls");
const INSTALLER: PCWSTR = w!("https://go.microsoft.com/fwlink/p/?LinkId=2124703");
const DOWNLOAD: PCWSTR = w!("Get WebView2");
const TBM_GETPOS: u32 = WM_USER;
const SS_NOPREFIX: u32 = 0x80;
const SS_ENDELLIPSIS: u32 = 0x4000;
const REFRESH: usize = 1;
const REFRESH_MILLISECONDS: u32 = 50;
const POSITIONS: f64 = 1000.0;
const ROW: i32 = 26;
const GAP: i32 = 8;
const MESSAGE: i32 = 52;
const BUTTON: (i32, i32) = (130, 26);

/// One line of controls. It shows whichever parameter is scrolled to its place.
struct Row {
    name: HWND,
    slider: HWND,
    value: HWND,
    shown: Cell<Option<(usize, u64)>>,
}

struct State {
    bridge: Rc<Bridge>,
    window: Cell<HWND>,
    message: Cell<HWND>,
    button: Cell<HWND>,
    font: Cell<HFONT>,
    scale: Cell<f64>,
    rows: RefCell<Vec<Row>>,
    first: Cell<usize>,
    is_dragged: Cell<bool>,
}

/// Native controls for every parameter, for computers where no web page can be shown.
pub(crate) struct Controls(Rc<State>);

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn module() -> HINSTANCE {
    let mut module = null_mut();
    let flags =
        GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
    // SAFETY: with this flag the name is any address inside the wanted module.
    unsafe { GetModuleHandleExW(flags, handle as *const () as PCWSTR, &mut module) };
    module
}

fn positions(params: &ParamStore, index: usize) -> f64 {
    let spec = params.spec(index);
    let (min, max) = spec.range();
    if spec.is_stepped() {
        (max - min).max(1.0)
    } else {
        POSITIONS
    }
}

fn set_text(window: HWND, text: &str) {
    // SAFETY: the text ends with a zero, and the system ignores a window that is gone.
    unsafe { SetWindowTextW(window, wide(text).as_ptr()) };
}

fn place(window: HWND, x: i32, y: i32, width: i32, height: i32) {
    let flags = SWP_NOZORDER | SWP_NOACTIVATE;
    // SAFETY: the system ignores a window that is gone.
    unsafe { SetWindowPos(window, null_mut(), x, y, width.max(0), height.max(0), flags) };
}

impl State {
    fn child(&self, class: PCWSTR, text: PCWSTR, style: u32) -> HWND {
        // SAFETY: the class and the text end with a zero, and the parent is this window.
        unsafe {
            let child = CreateWindowExW(
                0,
                class,
                text,
                WS_CHILD | WS_VISIBLE | style,
                0,
                0,
                0,
                0,
                self.window.get(),
                null_mut(),
                module(),
                null(),
            );
            SendMessageW(child, WM_SETFONT, self.font.get() as WPARAM, 0);
            child
        }
    }

    fn add_row(&self) -> Row {
        let slider = TBS_HORZ | TBS_NOTICKS;
        Row {
            name: self.child(w!("STATIC"), null(), SS_ENDELLIPSIS | SS_NOPREFIX),
            slider: self.child(TRACKBAR_CLASSW, null(), slider | WS_TABSTOP),
            value: self.child(w!("STATIC"), null(), SS_ENDELLIPSIS | SS_NOPREFIX),
            shown: Cell::new(None),
        }
    }

    fn units(&self, points: i32) -> i32 {
        (f64::from(points) * self.scale.get()).round() as i32
    }

    fn set_font(&self) {
        let mut metrics = NONCLIENTMETRICSW {
            cbSize: size_of::<NONCLIENTMETRICSW>() as u32,
            ..Default::default()
        };
        let dpi = (self.scale.get() * 96.0).round() as u32;
        let target = (&raw mut metrics).cast();
        // SAFETY: the structure is as large as `cbSize` says.
        let font = unsafe {
            SystemParametersInfoForDpi(SPI_GETNONCLIENTMETRICS, metrics.cbSize, target, 0, dpi);
            CreateFontIndirectW(&metrics.lfMessageFont)
        };
        let old = self.font.replace(font);
        for child in [self.message.get(), self.button.get()] {
            // SAFETY: the system ignores a window that does not exist.
            unsafe { SendMessageW(child, WM_SETFONT, font as WPARAM, 1) };
        }
        for row in self.rows.borrow().iter() {
            for child in [row.name, row.slider, row.value] {
                // SAFETY: as above.
                unsafe { SendMessageW(child, WM_SETFONT, font as WPARAM, 1) };
            }
        }
        // SAFETY: no control uses the old font any more.
        unsafe { DeleteObject(old) };
    }

    fn layout(&self) {
        let mut area = RECT::default();
        // SAFETY: `area` is valid for the call.
        unsafe { GetClientRect(self.window.get(), &mut area) };
        let gap = self.units(GAP);
        let width = area.right - gap * 2;
        let mut top = gap;
        place(self.message.get(), gap, top, width, self.units(MESSAGE));
        top += self.units(MESSAGE);
        if !self.button.get().is_null() {
            let (button, height) = (self.units(BUTTON.0), self.units(BUTTON.1));
            place(self.button.get(), gap, top, button, height);
            top += height + gap;
        }
        let height = self.units(ROW).max(1);
        let count = self.bridge.params().len();
        let fitting = usize::try_from((area.bottom - top) / height).unwrap_or(0);
        let fitting = fitting.min(count);
        while self.rows.borrow().len() < fitting {
            let row = self.add_row();
            self.rows.borrow_mut().push(row);
        }
        for row in self.rows.borrow_mut().drain(fitting..) {
            for child in [row.name, row.slider, row.value] {
                // SAFETY: this window made the child.
                unsafe { DestroyWindow(child) };
            }
        }
        for (line, row) in (0..).zip(self.rows.borrow().iter()) {
            let y = top + line * height;
            let (names, values) = (width * 35 / 100, width * 20 / 100);
            place(row.name, gap, y + height / 5, names, height * 4 / 5);
            place(row.slider, gap + names, y, width - names - values, height);
            place(
                row.value,
                gap + width - values,
                y + height / 5,
                values,
                height * 4 / 5,
            );
        }
        let scroll = SCROLLINFO {
            cbSize: size_of::<SCROLLINFO>() as u32,
            fMask: SIF_RANGE | SIF_PAGE,
            nMax: count.saturating_sub(1) as i32,
            nPage: fitting as u32,
            ..Default::default()
        };
        // SAFETY: `scroll` is valid for the call.
        unsafe { SetScrollInfo(self.window.get(), SB_VERT, &scroll, 1) };
        self.scroll_to(self.first.get() as i64);
    }

    fn scroll_to(&self, first: i64) {
        let most = self.bridge.params().len() - self.rows.borrow().len();
        let first = usize::try_from(first).unwrap_or(0).min(most);
        self.first.set(first);
        // SAFETY: the system ignores a window that is gone.
        unsafe { SetScrollPos(self.window.get(), SB_VERT, first as i32, 1) };
        self.refresh();
    }

    fn scroll(&self, action: SCROLLBAR_COMMAND) {
        let (first, page) = (self.first.get() as i64, self.rows.borrow().len() as i64);
        self.scroll_to(match action {
            SB_LINEUP => first - 1,
            SB_LINEDOWN => first + 1,
            SB_PAGEUP => first - page,
            SB_PAGEDOWN => first + page,
            SB_THUMBTRACK | SB_THUMBPOSITION => {
                let mut scroll = SCROLLINFO {
                    cbSize: size_of::<SCROLLINFO>() as u32,
                    fMask: SIF_TRACKPOS,
                    ..Default::default()
                };
                // SAFETY: `scroll` is valid for the call.
                unsafe { GetScrollInfo(self.window.get(), SB_VERT, &mut scroll) };
                i64::from(scroll.nTrackPos)
            }
            _ => return,
        });
    }

    fn refresh(&self) {
        let params = self.bridge.params();
        for (line, row) in self.rows.borrow().iter().enumerate() {
            let index = self.first.get() + line;
            let value = params.get(index);
            let now = (index, value.to_bits());
            let before = row.shown.replace(Some(now));
            if before == Some(now) {
                continue;
            }
            let spec = params.spec(index);
            let positions = positions(params, index);
            if before.is_none_or(|before| before.0 != index) {
                set_text(row.name, &spec.name);
                let page = (positions / 10.0).max(1.0) as LPARAM;
                // SAFETY: these messages carry plain numbers.
                unsafe {
                    SendMessageW(row.slider, TBM_SETRANGEMAX, 0, positions as LPARAM);
                    SendMessageW(row.slider, TBM_SETPAGESIZE, 0, page);
                }
            }
            set_text(row.value, &spec.to_text(value));
            if !self.bridge.is_held(index) {
                let position = (spec.to_normalized(value) * positions).round() as LPARAM;
                // SAFETY: this message carries plain numbers.
                unsafe { SendMessageW(row.slider, TBM_SETPOS, 1, position) };
            }
        }
    }

    fn slide(&self, slider: HWND, action: u32) {
        let line = self
            .rows
            .borrow()
            .iter()
            .position(|row| row.slider == slider);
        let Some(index) = line.map(|line| self.first.get() + line) else {
            return;
        };
        if action == TB_ENDTRACK {
            self.bridge.end(index);
            for row in self.rows.borrow().iter() {
                row.shown.set(None);
            }
            if self.is_dragged.take() && self.bridge.wants_keyboard() {
                // SAFETY: the system ignores a window that is gone.
                unsafe { SetFocus(GetParent(self.window.get())) };
            }
            return;
        }
        if action == TB_THUMBTRACK {
            self.is_dragged.set(true);
        }
        // SAFETY: this message carries no data.
        let position = unsafe { SendMessageW(slider, TBM_GETPOS, 0, 0) };
        let params = self.bridge.params();
        let normalized = position as f64 / positions(params, index);
        let value = params.spec(index).from_normalized(normalized);
        self.bridge.begin(index);
        self.bridge.change(index, value);
        self.refresh();
    }

    fn handle(&self, message: u32, first: WPARAM, second: LPARAM) -> bool {
        let action = (first & 0xFFFF) as u32;
        match message {
            WM_SIZE => self.layout(),
            WM_TIMER => self.refresh(),
            WM_HSCROLL => self.slide(second as HWND, action),
            WM_VSCROLL => self.scroll(action as SCROLLBAR_COMMAND),
            WM_MOUSEWHEEL => {
                let turned = ((first >> 16) & 0xFFFF) as u16 as i16;
                self.scroll_to(self.first.get() as i64 - i64::from(turned.signum()) * 3);
            }
            WM_COMMAND if second as HWND == self.button.get() && second != 0 => {
                // SAFETY: every text ends with a zero.
                unsafe {
                    let show = SW_SHOWNORMAL;
                    ShellExecuteW(null_mut(), w!("open"), INSTALLER, null(), null(), show);
                    SetFocus(GetParent(self.window.get()));
                }
            }
            _ => return false,
        }
        true
    }
}

unsafe extern "system" fn handle(
    window: HWND,
    message: u32,
    first: WPARAM,
    second: LPARAM,
) -> LRESULT {
    // SAFETY: the number is zero or the state that `Controls::open` stored, and `Controls` clears
    // it before letting go of the state.
    let state = unsafe {
        let state = GetWindowLongPtrW(window, GWLP_USERDATA) as *const State;
        (!state.is_null()).then(|| {
            Rc::increment_strong_count(state);
            Rc::from_raw(state)
        })
    };
    let mut is_done = false;
    if let Some(state) = state {
        contain(|| is_done = state.handle(message, first, second));
    }
    if is_done {
        return 0;
    }
    // SAFETY: the system passed these values to this window.
    unsafe { DefWindowProcW(window, message, first, second) }
}

impl Controls {
    /// Opens the controls below a message. `can_install` adds a button that downloads WebView2.
    pub(crate) fn open(
        parent: EditorWindow,
        bridge: Rc<Bridge>,
        message: &str,
        can_install: bool,
    ) -> Option<Self> {
        let RawWindowHandle::Win32(owner) = parent.parent else {
            return None;
        };
        let owner = owner.hwnd.get() as HWND;
        let classes = INITCOMMONCONTROLSEX {
            dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_BAR_CLASSES,
        };
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(handle),
            hInstance: module(),
            // SAFETY: a null module and this name ask for the system's arrow.
            hCursor: unsafe { LoadCursorW(null_mut(), IDC_ARROW) },
            hbrBackground: (COLOR_BTNFACE + 1) as usize as _,
            lpszClassName: CLASS,
            ..Default::default()
        };
        let (width, height) = (parent.bounds.width as i32, parent.bounds.height as i32);
        // SAFETY: the structures are complete, and the texts end with a zero.
        let window = unsafe {
            InitCommonControlsEx(&classes);
            RegisterClassExW(&class);
            CreateWindowExW(
                WS_EX_CONTROLPARENT,
                CLASS,
                null(),
                WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN | WS_VSCROLL,
                0,
                0,
                width,
                height,
                owner,
                null_mut(),
                module(),
                null(),
            )
        };
        if window.is_null() {
            return None;
        }
        let state = Rc::new(State {
            bridge,
            window: Cell::new(window),
            message: Cell::new(null_mut()),
            button: Cell::new(null_mut()),
            font: Cell::new(null_mut()),
            scale: Cell::new(1.0),
            rows: RefCell::default(),
            first: Cell::new(0),
            is_dragged: Cell::new(false),
        });
        state
            .message
            .set(state.child(w!("STATIC"), null(), SS_NOPREFIX));
        set_text(state.message.get(), message);
        if can_install {
            state
                .button
                .set(state.child(w!("BUTTON"), DOWNLOAD, WS_TABSTOP));
        }
        // SAFETY: `Drop` clears the pointer before the state goes away.
        unsafe {
            SetWindowLongPtrW(window, GWLP_USERDATA, Rc::as_ptr(&state) as _);
            SetTimer(window, REFRESH, REFRESH_MILLISECONDS, None);
        }
        let controls = Self(state);
        controls.set_bounds(parent.bounds);
        Some(controls)
    }

    pub(crate) fn set_bounds(&self, bounds: EditorBounds) {
        let state = &self.0;
        // SAFETY: the system returns zero for a window that is gone.
        let dpi = unsafe { GetDpiForWindow(state.window.get()) }.max(1);
        let scale = f64::from(dpi) / 96.0 * bounds.zoom;
        if state.scale.replace(scale) != scale || state.font.get().is_null() {
            state.set_font();
        }
        place(
            state.window.get(),
            0,
            0,
            bounds.width as i32,
            bounds.height as i32,
        );
        state.layout();
    }

    pub(crate) fn set_visible(&self, visible: bool) {
        let how = if visible { SW_SHOWNA } else { SW_HIDE };
        // SAFETY: the system ignores a window that is gone.
        unsafe { ShowWindow(self.0.window.get(), how) };
    }
}

impl Drop for Controls {
    fn drop(&mut self) {
        // SAFETY: the pointer is cleared first, so that no later message reaches the state. The
        // class stays registered while another plugin window uses it.
        unsafe {
            SetWindowLongPtrW(self.0.window.get(), GWLP_USERDATA, 0);
            DestroyWindow(self.0.window.get());
            DeleteObject(self.0.font.get());
            UnregisterClassW(CLASS, module());
        }
    }
}
