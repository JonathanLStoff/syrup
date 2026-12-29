use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::time::{Duration, Instant};

use keyboard_types::{Key, Modifiers, NamedKey};
use objc2::rc::Retained;
use objc2::runtime::NSObjectProtocol;
use objc2::{
    ClassType, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel,
};
use objc2_core_foundation::{CGAffineTransform, CGRect};
use objc2_foundation::{
    NSNotification, NSNotificationCenter, NSRunLoop, NSRunLoopCommonModes, NSSet, NSString, NSValue,
};
use objc2_quartz_core::CADisplayLink;
use objc2_ui_kit::{
    UIColor, UICoordinateSpace, UIEvent, UIKey, UIKeyInput, UIKeyModifierFlags,
    UIKeyboardFrameEndUserInfoKey, UIKeyboardType, UIKeyboardWillChangeFrameNotification, UIPress,
    UIPressesEvent, UITextAutocapitalizationType, UITextAutocorrectionType, UITextInputTraits,
    UITextSpellCheckingType, UITouch, UITouchType, UITraitEnvironment, UIView, UIViewAutoresizing,
};
use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, RawWindowHandle,
    UiKitWindowHandle, WindowHandle,
};
use syrup_events::contain;
use syrup_graphics::geometry::{Point, Size};
use syrup_graphics::{Color, WindowRenderer};

use crate::tree::{ComponentId, Handle, Tree};
use crate::{Event, KeyPress, Pointer, PointerKind, Role, TextField};

/// The space between a text field and the keyboard.
const MARGIN: f64 = 12.0;
/// Keeps animations from jumping after a pause.
const LONGEST_FRAME: Duration = Duration::from_millis(100);

#[derive(Debug, thiserror::Error)]
#[error("the window did not open: {0}")]
pub struct WindowError(String);

/// Where a [`ChildWindow`] opens.
#[derive(Clone, Copy, Debug)]
pub struct WindowOptions {
    /// The view of the host.
    pub parent: RawWindowHandle,
    /// In points.
    pub size: (u32, u32),
    /// How much larger to draw than the system already does for this screen.
    pub zoom: f64,
    pub background: Color,
}

/// A view inside of another one, such as the editor of a plugin in its host.
///
/// Its [`Tree`] lives on the main thread.
pub struct ChildWindow {
    view: Retained<WindowView>,
}

impl std::fmt::Debug for ChildWindow {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ChildWindow")
            .field("is_visible", &!self.view.isHidden())
            .finish_non_exhaustive()
    }
}

impl ChildWindow {
    /// Opens a view that fills its parent. The parent must stay valid until the window is dropped.
    ///
    /// `build` makes the components. Call this on the main thread.
    pub fn open(
        options: WindowOptions,
        build: impl FnOnce() -> Tree + Send + 'static,
    ) -> Result<Self, WindowError> {
        let failed = |text: &str| WindowError(text.to_owned());
        let main = MainThreadMarker::new().ok_or_else(|| failed("this is not the main thread"))?;
        let RawWindowHandle::UiKit(parent) = options.parent else {
            return Err(failed("the kind of the parent is unknown"));
        };
        // SAFETY: whoever opens a window promises that the parent is a view that stays valid.
        let parent = unsafe { parent.ui_view.cast::<UIView>().as_ref() };
        let view = WindowView::new(main, parent.bounds());
        let [red, green, blue, alpha] = options.background.components.map(f64::from);
        let background = UIColor::colorWithRed_green_blue_alpha(red, green, blue, alpha);
        parent.setBackgroundColor(Some(&background));
        parent.setClipsToBounds(true);
        view.setMultipleTouchEnabled(true);
        view.setAutoresizingMask(
            UIViewAutoresizing::FlexibleWidth | UIViewAutoresizing::FlexibleHeight,
        );
        parent.addSubview(&view);
        let window = Self { view };
        window.view.start(build(), &options)?;
        Ok(window)
    }

    /// Follows the parent. The units are those of [`WindowOptions`].
    pub fn set_size(&self, (width, height): (u32, u32), zoom: f64) {
        let mut frame = self.view.frame();
        frame.size.width = width.into();
        frame.size.height = height.into();
        self.view.setFrame(frame);
        self.view.change(move |shown| shown.tree.zoom = zoom);
    }

    pub fn set_visible(&self, is_visible: bool) {
        self.view.setHidden(!is_visible);
        if is_visible {
            self.view.change(|shown| {
                let root = shown.tree.root();
                shown.tree.repaint(root);
            });
        }
    }

    /// Changes the components from any code that has the window. It runs now, or soon if the
    /// components are busy.
    pub fn run(&self, task: impl FnOnce(&mut Tree) + Send + 'static) {
        self.view.change(|shown| task(&mut shown.tree));
    }
}

impl Drop for ChildWindow {
    fn drop(&mut self) {
        self.view.stop();
    }
}

/// The view, as the renderer sees it.
#[derive(Clone)]
struct Surface(Retained<WindowView>);

impl HasWindowHandle for Surface {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let view = NonNull::from(&*self.0).cast::<c_void>();
        let handle = RawWindowHandle::UiKit(UiKitWindowHandle::new(view));
        // SAFETY: this holds the view, so it is alive as long as the borrow.
        Ok(unsafe { WindowHandle::borrow_raw(handle) })
    }
}

impl HasDisplayHandle for Surface {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        Ok(DisplayHandle::uikit())
    }
}

struct Shown {
    tree: Tree,
    renderer: WindowRenderer<Surface>,
    /// In points of the system.
    size: Size,
    /// How many pixels a point of the system has.
    density: f64,
    zoom: f64,
    /// The touches on the screen, with a small number for each.
    touches: Vec<(usize, u64)>,
    last_frame: Option<Instant>,
    /// Whether the system had no room for the last picture.
    is_blocked: bool,
}

impl Shown {
    fn pixels(&self) -> (u32, u32) {
        let size = (self.size * self.density).round();
        (size.width as u32, size.height as u32)
    }

    fn place(&mut self) {
        self.renderer
            .resize(self.pixels(), self.density * self.zoom);
        let root = self.tree.root();
        self.tree.zoom = self.zoom;
        self.tree
            .set_bounds(root, (self.size / self.zoom).to_rect());
        self.tree.repaint(root);
    }

    fn needs_frame(&self) -> bool {
        self.is_blocked || self.tree.is_dirty() || self.tree.is_animated()
    }

    fn frame(&mut self) {
        let now = Instant::now();
        if self.tree.is_animated() {
            let elapsed = self.last_frame.map_or(Duration::ZERO, |last| now - last);
            self.tree.frame(elapsed.min(LONGEST_FRAME));
            self.last_frame = Some(now);
        } else {
            self.last_frame = None;
        }
        let areas = self.tree.take_dirty();
        if areas.is_empty() {
            self.is_blocked = false;
            return;
        }
        let tree = &mut self.tree;
        let drawn = self
            .renderer
            .draw(&areas, |graphics, area| tree.paint(graphics, area));
        self.is_blocked = match drawn {
            Ok(is_shown) => !is_shown,
            Err(error) => {
                tracing::warn!("the window kept its picture: {error}");
                false
            }
        };
        if self.is_blocked {
            for area in areas {
                self.tree.repaint_area(self.tree.root(), area);
            }
        }
    }

    /// The number of a touch. It gets the lowest free one when it begins.
    fn finger(&mut self, touch: usize, phase: Phase) -> Option<u64> {
        let known = self.touches.iter().position(|(other, _)| *other == touch);
        match (phase, known) {
            (Phase::Down, None) => {
                let is_free = |id: &u64| self.touches.iter().all(|(_, other)| other != id);
                let id = (0..).find(is_free)?;
                self.touches.push((touch, id));
                Some(id)
            }
            (Phase::Down | Phase::Move, Some(index)) => Some(self.touches[index].1),
            (Phase::Up | Phase::Cancel, Some(index)) => Some(self.touches.swap_remove(index).1),
            (_, None) => None,
        }
    }

    fn touch(&mut self, touch: usize, phase: Phase, mut pointer: Pointer) {
        let Some(id) = self.finger(touch, phase) else {
            return;
        };
        pointer.id = id;
        pointer.position = (pointer.position.to_vec2() / self.zoom).to_point();
        self.tree.input(&match phase {
            Phase::Down => Event::Down(pointer),
            Phase::Move => Event::Move(pointer),
            Phase::Up => Event::Up(pointer),
            Phase::Cancel => Event::Cancel,
        });
    }

    fn key(&mut self, key: Key, modifiers: Modifiers) -> bool {
        let press = KeyPress {
            key,
            modifiers,
            is_repeat: false,
        };
        let is_used = self.tree.input(&Event::KeyDown(press.clone()));
        self.tree.input(&Event::KeyUp(press)) || is_used
    }

    fn text(&mut self, text: &str) {
        for part in text.split_inclusive('\n') {
            let line = part.trim_end_matches('\n');
            if !line.is_empty() {
                self.tree.input(&Event::Text(line.to_owned()));
            }
            if line.len() < part.len() {
                let focus = self.tree.focus();
                self.key(Key::Named(NamedKey::Enter), Modifiers::empty());
                let next = self.text_field();
                if next.is_none() || next == focus {
                    self.tree.set_focus(None);
                }
            }
        }
    }

    /// The component that gets typed text.
    fn text_field(&self) -> Option<ComponentId> {
        let focus = self.tree.focus()?;
        let is_text = self.tree.describe(focus)?.role == Role::TextField;
        is_text.then_some(focus)
    }
}

#[derive(Clone, Copy)]
enum Phase {
    Down,
    Move,
    Up,
    Cancel,
}

type Waiting = Box<dyn FnOnce(&mut Shown)>;

#[derive(Default)]
struct State {
    /// Empty before the window opens and after it closes.
    shown: RefCell<Option<Shown>>,
    /// What happened while the components were busy.
    waiting: RefCell<VecDeque<Waiting>>,
    clock: RefCell<Option<Retained<CADisplayLink>>>,
    /// Where the keyboard of the system is on the screen.
    keyboard: Cell<Option<CGRect>>,
    /// Whether the keyboard of the system belongs to a text field in this window.
    is_typing: Cell<bool>,
    has_numbers: Cell<bool>,
}

define_class!(
    // SAFETY: `UIView` allows subclasses, and this has no `Drop`.
    #[unsafe(super(UIView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = State]
    struct WindowView;

    impl WindowView {
        #[unsafe(method(layoutSubviews))]
        fn layout_subviews(&self) {
            // SAFETY: the parent class has this method.
            let _: () = unsafe { msg_send![super(self), layoutSubviews] };
            self.follow_size();
        }

        #[unsafe(method(didMoveToWindow))]
        fn did_move_to_window(&self) {
            // SAFETY: the parent class has this method.
            let _: () = unsafe { msg_send![super(self), didMoveToWindow] };
            self.follow_size();
        }

        #[unsafe(method(showFrame:))]
        fn show_frame(&self, _clock: &CADisplayLink) {
            self.change(Shown::frame);
        }

        #[unsafe(method(keyboardMoved:))]
        fn keyboard_moved(&self, notification: &NSNotification) {
            // SAFETY: the system sends the frame under this name.
            let frame = notification.userInfo().and_then(|info| unsafe {
                let frame: Option<Retained<NSValue>> =
                    msg_send![&*info, objectForKey: UIKeyboardFrameEndUserInfoKey];
                frame.map(|frame| -> CGRect { msg_send![&*frame, CGRectValue] })
            });
            self.ivars().keyboard.set(frame);
            self.change(|_| {});
        }

        #[unsafe(method(touchesBegan:withEvent:))]
        fn touches_began(&self, touches: &NSSet<UITouch>, _event: Option<&UIEvent>) {
            self.touches(touches, Phase::Down);
        }

        #[unsafe(method(touchesMoved:withEvent:))]
        fn touches_moved(&self, touches: &NSSet<UITouch>, _event: Option<&UIEvent>) {
            self.touches(touches, Phase::Move);
        }

        #[unsafe(method(touchesEnded:withEvent:))]
        fn touches_ended(&self, touches: &NSSet<UITouch>, _event: Option<&UIEvent>) {
            self.touches(touches, Phase::Up);
        }

        #[unsafe(method(touchesCancelled:withEvent:))]
        fn touches_cancelled(&self, touches: &NSSet<UITouch>, _event: Option<&UIEvent>) {
            self.touches(touches, Phase::Cancel);
        }

        #[unsafe(method(canBecomeFirstResponder))]
        fn can_become_first_responder(&self) -> bool {
            true
        }

        #[unsafe(method(resignFirstResponder))]
        fn resign_first_responder(&self) -> bool {
            // SAFETY: the parent class has this method.
            let has_resigned: bool = unsafe { msg_send![super(self), resignFirstResponder] };
            if has_resigned && self.ivars().is_typing.replace(false) {
                self.change(|shown| shown.tree.set_focus(None));
            }
            has_resigned
        }

        #[unsafe(method(pressesBegan:withEvent:))]
        fn presses_began(&self, presses: &NSSet<UIPress>, event: Option<&UIPressesEvent>) {
            let main = self.mtm();
            let keys: Vec<_> = presses.iter().filter_map(|press| press.key(main).and_then(|key| key_of(&key))).collect();
            if keys.is_empty() {
                // SAFETY: the parent class has this method.
                let _: () =
                    unsafe { msg_send![super(self), pressesBegan: presses, withEvent: event] };
                return;
            }
            self.change(move |shown| {
                for (key, modifiers) in keys {
                    shown.key(key, modifiers);
                }
            });
        }
    }

    unsafe impl NSObjectProtocol for WindowView {}

    unsafe impl UITextInputTraits for WindowView {
        #[unsafe(method(keyboardType))]
        fn keyboard_type(&self) -> UIKeyboardType {
            if self.ivars().has_numbers.get() {
                UIKeyboardType::NumbersAndPunctuation
            } else {
                UIKeyboardType::Default
            }
        }

        #[unsafe(method(autocapitalizationType))]
        fn autocapitalization_type(&self) -> UITextAutocapitalizationType {
            UITextAutocapitalizationType::None
        }

        #[unsafe(method(autocorrectionType))]
        fn autocorrection_type(&self) -> UITextAutocorrectionType {
            UITextAutocorrectionType::No
        }

        #[unsafe(method(spellCheckingType))]
        fn spell_checking_type(&self) -> UITextSpellCheckingType {
            UITextSpellCheckingType::No
        }
    }

    unsafe impl UIKeyInput for WindowView {
        #[unsafe(method(hasText))]
        fn has_text(&self) -> bool {
            true
        }

        #[unsafe(method(insertText:))]
        fn insert_text(&self, text: &NSString) {
            let text = text.to_string();
            self.change(move |shown| shown.text(&text));
        }

        #[unsafe(method(deleteBackward))]
        fn delete_backward(&self) {
            self.change(|shown| {
                shown.key(Key::Named(NamedKey::Backspace), Modifiers::empty());
            });
        }
    }
);

impl WindowView {
    fn new(main: MainThreadMarker, frame: CGRect) -> Retained<Self> {
        let this = Self::alloc(main).set_ivars(State::default());
        // SAFETY: this is the usual constructor of a view.
        unsafe { msg_send![super(this), initWithFrame: frame] }
    }

    fn extent(&self) -> (Size, f64) {
        let size = self.bounds().size;
        // SAFETY: this is a plain number of a live view.
        let density = unsafe { self.traitCollection().displayScale() };
        (Size::new(size.width, size.height), density.max(1.0))
    }

    fn start(&self, tree: Tree, options: &WindowOptions) -> Result<(), WindowError> {
        // SAFETY: a live object can be held once more.
        let this = unsafe { Retained::retain(std::ptr::from_ref(self).cast_mut()) };
        let this = this.ok_or_else(|| WindowError("the view is gone".to_owned()))?;
        let (size, density) = self.extent();
        let pixels = (size * density).round();
        let renderer = WindowRenderer::new(
            Surface(this),
            (pixels.width as u32, pixels.height as u32),
            density * options.zoom,
            options.background,
        )
        .map_err(|error| WindowError(error.to_string()))?;
        self.ivars().shown.replace(Some(Shown {
            tree,
            renderer,
            size,
            density,
            zoom: options.zoom,
            touches: Vec::new(),
            last_frame: None,
            is_blocked: false,
        }));
        // SAFETY: the view has this method, and `stop` ends the clock, which holds the view.
        let clock =
            unsafe { CADisplayLink::displayLinkWithTarget_selector(self, sel!(showFrame:)) };
        // SAFETY: this is the main thread, whose loop runs as long as the app.
        unsafe { clock.addToRunLoop_forMode(&NSRunLoop::mainRunLoop(), NSRunLoopCommonModes) };
        self.ivars().clock.replace(Some(clock));
        // SAFETY: the view has this method, and `stop` ends the calls.
        unsafe {
            NSNotificationCenter::defaultCenter().addObserver_selector_name_object(
                self,
                sel!(keyboardMoved:),
                Some(UIKeyboardWillChangeFrameNotification),
                None,
            );
        }
        self.change(Shown::place);
        Ok(())
    }

    fn stop(&self) {
        if let Some(clock) = self.ivars().clock.take() {
            clock.invalidate();
        }
        // SAFETY: the view observes nothing else.
        unsafe { NSNotificationCenter::defaultCenter().removeObserver(self) };
        self.ivars().is_typing.set(false);
        self.resignFirstResponder();
        self.removeFromSuperview();
        self.ivars().waiting.take();
        let shown = self.ivars().shown.take();
        contain(|| drop(shown));
    }

    fn follow_size(&self) {
        let (size, density) = self.extent();
        self.change(move |shown| {
            if shown.size != size || shown.density != density {
                (shown.size, shown.density) = (size, density);
                shown.place();
            }
        });
    }

    /// Changes the window, now or as soon as the change that is running is over.
    fn change(&self, change: impl FnOnce(&mut Shown) + 'static) {
        let state = self.ivars();
        state.waiting.borrow_mut().push_back(Box::new(change));
        let Ok(mut place) = state.shown.try_borrow_mut() else {
            return;
        };
        let Some(shown) = &mut *place else {
            return;
        };
        loop {
            let Some(change) = state.waiting.borrow_mut().pop_front() else {
                break;
            };
            contain(|| change(shown));
        }
        contain(|| {
            if shown.tree.zoom != shown.zoom {
                shown.zoom = shown.tree.zoom;
                shown.place();
            }
        });
        let needs_frame = shown.needs_frame();
        let field = shown.text_field().map(|field| {
            let bottom = shown.tree.position(field).y + shown.tree.bounds(field).height();
            let field = shown.tree.get(Handle::<TextField>::new(field));
            let has_numbers = field.is_some_and(TextField::has_numbers);
            (bottom * shown.zoom, has_numbers)
        });
        let is_typing = field.is_some();
        drop(place);
        if let Some(clock) = &*state.clock.borrow() {
            clock.setPaused(!needs_frame);
        }
        let has_numbers = field.is_some_and(|(_, has_numbers)| has_numbers);
        if state.has_numbers.replace(has_numbers) != has_numbers && state.is_typing.get() {
            self.reloadInputViews();
        }
        if state.is_typing.replace(is_typing) != is_typing {
            if is_typing {
                self.becomeFirstResponder();
            } else {
                self.resignFirstResponder();
            }
        }
        self.avoid_keyboard(field.map(|(bottom, _)| bottom));
    }

    /// Moves up as far as it takes to show a text field, whose lower edge is `bottom`.
    fn avoid_keyboard(&self, bottom: Option<f64>) {
        let hidden = || {
            let keyboard = self.ivars().keyboard.get()?;
            let (parent, window) = (self.superview()?, self.window()?);
            let screen = window.screen().coordinateSpace();
            let keyboard = parent.convertRect_fromCoordinateSpace(keyboard, &screen);
            Some(bottom? + MARGIN - keyboard.origin.y)
        };
        let shift = hidden().map_or(0.0, |hidden| hidden.max(0.0));
        if self.transform().ty != -shift {
            // SAFETY: these class methods take plain values, and the calls come in a pair.
            unsafe {
                let none = std::ptr::null::<c_void>();
                let _: () = msg_send![
                    UIView::class(),
                    beginAnimations: None::<&NSString>,
                    context: none.cast_mut(),
                ];
                let _: () = msg_send![UIView::class(), setAnimationDuration: 0.25_f64];
            }
            self.setTransform(CGAffineTransform {
                a: 1.0,
                b: 0.0,
                c: 0.0,
                d: 1.0,
                tx: 0.0,
                ty: -shift,
            });
            // SAFETY: this ends the pair.
            let _: () = unsafe { msg_send![UIView::class(), commitAnimations] };
        }
    }

    fn touches(&self, touches: &NSSet<UITouch>, phase: Phase) {
        let touches: Vec<_> = touches
            .iter()
            .map(|touch| (Retained::as_ptr(&touch) as usize, self.pointer(&touch)))
            .collect();
        self.change(move |shown| {
            for (touch, pointer) in touches {
                shown.touch(touch, phase, pointer);
            }
        });
    }

    fn pointer(&self, touch: &UITouch) -> Pointer {
        let place = touch.preciseLocationInView(Some(self));
        let kind = match touch.r#type() {
            UITouchType::Pencil => PointerKind::Pen,
            UITouchType::IndirectPointer => PointerKind::Mouse,
            _ => PointerKind::Touch,
        };
        let mut pointer = Pointer {
            kind,
            position: Point::new(place.x, place.y),
            ..Pointer::default()
        };
        if kind == PointerKind::Pen {
            let strongest = touch.maximumPossibleForce();
            if strongest > 0.0 {
                pointer.pressure = (touch.force() / strongest).clamp(0.0, 1.0) as f32;
            }
            let (across, down) = touch.azimuthAngleInView(Some(self)).sin_cos();
            let lean = touch.altitudeAngle().tan().max(1e-6).recip();
            let degrees = |part: f64| (part * lean).atan().to_degrees() as f32;
            pointer.tilt = (degrees(down), degrees(across));
        }
        pointer
    }
}

/// The keys that do not arrive as text.
fn key_of(key: &UIKey) -> Option<(Key, Modifiers)> {
    let flags = key.modifierFlags();
    let mut modifiers = Modifiers::empty();
    for (flag, modifier) in [
        (UIKeyModifierFlags::Shift, Modifiers::SHIFT),
        (UIKeyModifierFlags::Control, Modifiers::CONTROL),
        (UIKeyModifierFlags::Alternate, Modifiers::ALT),
        (UIKeyModifierFlags::Command, Modifiers::META),
    ] {
        modifiers.set(modifier, flags.contains(flag));
    }
    let named = match key.keyCode().0 {
        0x29 => NamedKey::Escape,
        0x2B => NamedKey::Tab,
        0x4A => NamedKey::Home,
        0x4B => NamedKey::PageUp,
        0x4C => NamedKey::Delete,
        0x4D => NamedKey::End,
        0x4E => NamedKey::PageDown,
        0x4F => NamedKey::ArrowRight,
        0x50 => NamedKey::ArrowLeft,
        0x51 => NamedKey::ArrowDown,
        0x52 => NamedKey::ArrowUp,
        _ if modifiers.intersects(Modifiers::META | Modifiers::CONTROL) => {
            let text = key.charactersIgnoringModifiers().to_string();
            return (!text.is_empty()).then_some((Key::Character(text), modifiers));
        }
        _ => return None,
    };
    Some((Key::Named(named), modifiers))
}
