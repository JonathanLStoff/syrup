//! Turns hidden windows into popups, and puts them next to the window of the interface.
//!
//! Areas are relative to the top left corner of that window. They are in pixels on Windows and
//! Linux, and in points on macOS.

pub(crate) use system::Screen;

#[cfg(windows)]
mod system {
    use std::mem::size_of;

    use baseview::PlatformHandle;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use syrup_graphics::geometry::Rect;
    use windows_sys::Win32::Foundation::{HWND, POINT};
    use windows_sys::Win32::Graphics::Dwm::{
        DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUNDSMALL, DwmSetWindowAttribute,
    };
    use windows_sys::Win32::Graphics::Gdi::{
        ClientToScreen, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GWL_STYLE, HWND_TOPMOST, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_SHOWWINDOW,
        SetWindowLongPtrW, SetWindowPos, WS_CLIPSIBLINGS, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
        WS_EX_TOPMOST, WS_POPUP,
    };

    #[derive(Debug)]
    pub(crate) struct Screen;

    fn native(window: &PlatformHandle) -> Option<HWND> {
        match window.window_handle().ok()?.as_raw() {
            RawWindowHandle::Win32(handle) => Some(handle.hwnd.get() as HWND),
            _ => None,
        }
    }

    fn corner(window: HWND) -> Option<POINT> {
        let mut corner = POINT { x: 0, y: 0 };
        // SAFETY: `corner` is writable, and a window that is gone is an error.
        let is_known = unsafe { ClientToScreen(window, &raw mut corner) };
        (is_known != 0).then_some(corner)
    }

    impl Screen {
        pub(crate) fn new() -> Option<Self> {
            Some(Self)
        }

        pub(crate) fn room(&self, window: &PlatformHandle) -> Option<Rect> {
            let window = native(window)?;
            let corner = corner(window)?;
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            // SAFETY: `info` is writable and knows its size.
            let is_known = unsafe {
                let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
                GetMonitorInfoW(monitor, &raw mut info)
            };
            let area = info.rcWork;
            let place = |position: i32, corner: i32| f64::from(position - corner);
            (is_known != 0).then(|| {
                Rect::new(
                    place(area.left, corner.x),
                    place(area.top, corner.y),
                    place(area.right, corner.x),
                    place(area.bottom, corner.y),
                )
            })
        }

        pub(crate) fn prepare(&self, popup: &PlatformHandle) -> Option<()> {
            let popup = native(popup)?;
            let style = WS_POPUP | WS_CLIPSIBLINGS;
            let extra = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
            let corners = DWMWCP_ROUNDSMALL;
            // SAFETY: the window belongs to this thread, and the attribute has the size of `corners`.
            // Versions of Windows without round corners refuse the attribute.
            unsafe {
                SetWindowLongPtrW(popup, GWL_STYLE, style as isize);
                SetWindowLongPtrW(popup, GWL_EXSTYLE, extra as isize);
                DwmSetWindowAttribute(
                    popup,
                    DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                    (&raw const corners).cast(),
                    size_of_val(&corners) as u32,
                );
            }
            Some(())
        }

        /// Moves a popup and shows it.
        pub(crate) fn place(
            &self,
            window: &PlatformHandle,
            popup: &PlatformHandle,
            area: Rect,
            last: &mut Option<[i32; 4]>,
        ) -> Option<()> {
            let corner = corner(native(window)?)?;
            let place = [
                corner.x + area.x0.round() as i32,
                corner.y + area.y0.round() as i32,
                area.width().ceil() as i32,
                area.height().ceil() as i32,
            ];
            if last.replace(place) == Some(place) {
                return Some(());
            }
            let popup = native(popup)?;
            let [left, top, width, height] = place;
            let flags = SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED;
            // SAFETY: the window belongs to this thread.
            unsafe { SetWindowPos(popup, HWND_TOPMOST, left, top, width, height, flags) };
            Some(())
        }
    }
}

#[cfg(target_os = "linux")]
mod system {
    use baseview::PlatformHandle;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use syrup_graphics::geometry::{Point, Rect};
    use x11rb::connection::Connection;
    use x11rb::protocol::randr::ConnectionExt as _;
    use x11rb::protocol::xproto::{
        ChangeWindowAttributesAux, ConfigureWindowAux, ConnectionExt as _, StackMode,
    };
    use x11rb::rust_connection::RustConnection;

    #[derive(Debug)]
    pub(crate) struct Screen {
        connection: RustConnection,
        root: u32,
    }

    fn native(window: &PlatformHandle) -> Option<u32> {
        match window.window_handle().ok()?.as_raw() {
            RawWindowHandle::Xlib(handle) => u32::try_from(handle.window).ok(),
            RawWindowHandle::Xcb(handle) => Some(handle.window.get()),
            _ => None,
        }
    }

    impl Screen {
        pub(crate) fn new() -> Option<Self> {
            let (connection, screen) = x11rb::connect(None).ok()?;
            let root = connection.setup().roots.get(screen)?.root;
            Some(Self { connection, root })
        }

        fn corner(&self, window: &PlatformHandle) -> Option<(i32, i32)> {
            let request = self
                .connection
                .translate_coordinates(native(window)?, self.root, 0, 0);
            let corner = request.ok()?.reply().ok()?;
            Some((corner.dst_x.into(), corner.dst_y.into()))
        }

        pub(crate) fn room(&self, window: &PlatformHandle) -> Option<Rect> {
            let (x, y) = self.corner(window)?;
            let size = self.connection.get_geometry(native(window)?).ok()?;
            let size = size.reply().ok()?;
            let middle = (
                x + i32::from(size.width) / 2,
                y + i32::from(size.height) / 2,
            );
            let area = |left: i16, top: i16, width: u16, height: u16| {
                let corner = Point::new(f64::from(left), f64::from(top));
                Rect::from_origin_size(corner, (f64::from(width), f64::from(height)))
            };
            let middle = Point::new(middle.0.into(), middle.1.into());
            let monitors = self.connection.randr_get_monitors(self.root, true).ok()?;
            let monitors = monitors.reply().map(|reply| reply.monitors);
            let monitors = monitors.unwrap_or_default().into_iter();
            let mut areas =
                monitors.map(|monitor| area(monitor.x, monitor.y, monitor.width, monitor.height));
            let room = areas.find(|area| area.contains(middle)).or_else(|| {
                let whole = self.connection.get_geometry(self.root).ok()?.reply().ok()?;
                Some(area(0, 0, whole.width, whole.height))
            })?;
            Some(room - Point::new(x.into(), y.into()).to_vec2())
        }

        pub(crate) fn prepare(&self, popup: &PlatformHandle) -> Option<()> {
            let changes = ChangeWindowAttributesAux::new().override_redirect(1);
            let request = self
                .connection
                .change_window_attributes(native(popup)?, &changes);
            request.ok()?.check().ok()
        }

        /// Moves a popup and shows it.
        pub(crate) fn place(
            &self,
            window: &PlatformHandle,
            popup: &PlatformHandle,
            area: Rect,
            last: &mut Option<[i32; 4]>,
        ) -> Option<()> {
            let (x, y) = self.corner(window)?;
            let place = [
                x + area.x0.round() as i32,
                y + area.y0.round() as i32,
                area.width().ceil() as i32,
                area.height().ceil() as i32,
            ];
            if last.replace(place) == Some(place) {
                return Some(());
            }
            let popup = native(popup)?;
            let [left, top, width, height] = place;
            let changes = ConfigureWindowAux::new()
                .x(left)
                .y(top)
                .width(width.max(1).cast_unsigned())
                .height(height.max(1).cast_unsigned())
                .stack_mode(StackMode::ABOVE);
            self.connection.configure_window(popup, &changes).ok()?;
            self.connection.map_window(popup).ok()?.check().ok()
        }
    }
}

#[cfg(target_os = "macos")]
mod system {
    use baseview::PlatformHandle;
    use objc2_app_kit::{NSPopUpMenuWindowLevel, NSView, NSWindowStyleMask};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use syrup_graphics::geometry::Rect;

    #[derive(Debug)]
    pub(crate) struct Screen;

    /// Runs something with the view of a window. Everything here is on the main thread, because
    /// windows are nowhere else on macOS.
    fn with_view<R>(window: &PlatformHandle, run: impl FnOnce(&NSView) -> Option<R>) -> Option<R> {
        match window.window_handle().ok()?.as_raw() {
            RawWindowHandle::AppKit(handle) => {
                // SAFETY: the handle keeps its view while it is borrowed.
                run(unsafe { handle.ns_view.cast::<NSView>().as_ref() })
            }
            _ => None,
        }
    }

    impl Screen {
        pub(crate) fn new() -> Option<Self> {
            Some(Self)
        }

        pub(crate) fn room(&self, window: &PlatformHandle) -> Option<Rect> {
            with_view(window, |view| {
                let window = view.window()?;
                let place =
                    window.convertRectToScreen(view.convertRect_toView(view.bounds(), None));
                let screen = window.screen()?.visibleFrame();
                let top = place.origin.y + place.size.height;
                Some(Rect::new(
                    screen.origin.x - place.origin.x,
                    top - screen.origin.y - screen.size.height,
                    screen.origin.x + screen.size.width - place.origin.x,
                    top - screen.origin.y,
                ))
            })
        }

        pub(crate) fn prepare(&self, popup: &PlatformHandle) -> Option<()> {
            with_view(popup, |view| {
                let window = view.window()?;
                window.setStyleMask(NSWindowStyleMask::Borderless);
                window.setLevel(NSPopUpMenuWindowLevel);
                window.setHasShadow(true);
                Some(())
            })
        }

        /// Moves a popup and shows it.
        pub(crate) fn place(
            &self,
            window: &PlatformHandle,
            popup: &PlatformHandle,
            area: Rect,
            last: &mut Option<[i32; 4]>,
        ) -> Option<()> {
            let mut frame = with_view(window, |view| {
                let place = view.convertRect_toView(view.bounds(), None);
                Some(view.window()?.convertRectToScreen(place))
            })?;
            let top = frame.origin.y + frame.size.height;
            frame.origin.x += area.x0;
            frame.origin.y = top - area.y1;
            frame.size.width = area.width();
            frame.size.height = area.height();
            let place = [
                frame.origin.x,
                frame.origin.y,
                frame.size.width,
                frame.size.height,
            ];
            let place = place.map(|value| value.round() as i32);
            if last.replace(place) == Some(place) {
                return Some(());
            }
            with_view(popup, |view| {
                let window = view.window()?;
                window.setFrame_display(frame, true);
                window.orderFrontRegardless();
                Some(())
            })
        }
    }
}
