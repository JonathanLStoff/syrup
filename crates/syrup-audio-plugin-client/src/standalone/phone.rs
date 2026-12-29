use std::cell::{Cell, RefCell};
use std::ffi::{CString, c_char, c_int};
use std::ptr;
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::Duration;

use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, NSObjectProtocol};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::NSString;
use objc2_ui_kit::{
    UIApplicationDelegate, UIButton, UIButtonType, UIColor, UIControlEvents, UIControlState,
    UIEdgeInsets, UIFont, UIImage, UILabel, UIResponder, UIScene, UISceneConnectionOptions,
    UISceneDelegate, UISceneSession, UIStatusBarStyle, UIView, UIViewController, UIWindow,
    UIWindowScene, UIWindowSceneDelegate,
};
use syrup_audio_processors_headless::{
    Editor, EditorHost, ParamEdit, ParamStore, Plugin, PluginError,
};
use syrup_core::files::Location;
use syrup_events::{Timer, contain};
use syrup_gui_extra::WebEvents;

use crate::app::App;
use crate::apple::editor_view;
use crate::editor::Session;

const DEVICE_INTERVAL: Duration = Duration::from_millis(500);
const BAR_HEIGHT: f64 = 40.0;
const BUTTON_WIDTH: f64 = 64.0;

type Make = fn() -> Result<Rc<dyn Player>, PluginError>;

static MAKE: OnceLock<Make> = OnceLock::new();

/// Opens the app and plays through the phone. It does not return. Call it from `main`.
///
/// Devices, parameters and the plugin's own data are kept for the next time. The button at the top
/// opens the audio and MIDI settings.
pub fn run<P: Plugin>() -> Result<(), PluginError> {
    unsafe extern "C-unwind" {
        fn UIApplicationMain(
            count: c_int,
            arguments: *mut *mut c_char,
            application: Option<&NSString>,
            delegate: Option<&NSString>,
        ) -> c_int;
    }
    let _ = MAKE.set(make::<P>);
    let main = MainThreadMarker::new().ok_or("the app must start on the main thread")?;
    let _ = (PhoneApp::class_of(main), PhoneScene::class_of(main));
    let texts: Vec<_> = std::env::args()
        .filter_map(|text| CString::new(text).ok())
        .collect();
    let mut arguments: Vec<_> = texts.iter().map(|text| text.as_ptr().cast_mut()).collect();
    arguments.push(ptr::null_mut());
    let delegate = NSString::from_str("SyrupApp");
    // SAFETY: the arguments live during the call, which never returns, and the class exists.
    let code = unsafe {
        UIApplicationMain(
            texts.len() as c_int,
            arguments.as_mut_ptr(),
            None,
            Some(&delegate),
        )
    };
    Err(format!("the app ended with {code}").into())
}

/// An [`App`] of any plugin.
trait Player {
    fn title(&self) -> String;
    fn params(&self) -> ParamStore;
    fn editor(&self) -> Option<Box<dyn Editor>>;
    fn settings(&self) -> (Box<dyn Editor>, WebEvents);
    fn needs_settings(&self) -> bool;
    fn poll(&self, settings: Option<&WebEvents>);
    fn save(&self);
}

impl<P: Plugin> Player for RefCell<App<P>> {
    fn title(&self) -> String {
        self.borrow().descriptor().name.clone()
    }

    fn params(&self) -> ParamStore {
        self.borrow().params().clone()
    }

    fn editor(&self) -> Option<Box<dyn Editor>> {
        self.borrow_mut().editor()
    }

    fn settings(&self) -> (Box<dyn Editor>, WebEvents) {
        let editor = self.borrow().settings();
        let events = editor.events();
        (Box::new(editor), events)
    }

    fn needs_settings(&self) -> bool {
        self.borrow().needs_settings()
    }

    fn poll(&self, settings: Option<&WebEvents>) {
        self.borrow().poll(settings);
    }

    fn save(&self) {
        self.borrow().save();
    }
}

fn make<P: Plugin>() -> Result<Rc<dyn Player>, PluginError> {
    let descriptor = P::descriptor();
    let folder = Location::Settings.for_product(&descriptor.vendor, &descriptor.name)?;
    Ok(Rc::new(RefCell::new(App::<P>::open(&folder)?)))
}

struct Host {
    params: ParamStore,
    controller: Option<Weak<PhoneController>>,
}

impl EditorHost for Host {
    fn params(&self) -> &ParamStore {
        &self.params
    }

    fn edit(&self, edit: ParamEdit) {
        self.params.edit(edit);
    }

    fn request_size(&self, _width: u32, _height: u32) -> bool {
        false
    }

    fn wants_keyboard(&self) -> bool {
        false
    }

    fn show_menu(&self, _index: Option<usize>, _x: u32, _y: u32) -> bool {
        let controller = self.controller.as_ref().and_then(Weak::load);
        if let Some(controller) = &controller {
            controller.show_settings();
        }
        controller.is_some()
    }
}

/// The parts of the screen.
struct Parts {
    title: Retained<UILabel>,
    button: Retained<UIButton>,
    editor: Option<Retained<UIView>>,
    settings: Option<(Retained<UIView>, WebEvents)>,
    player: Option<Rc<dyn Player>>,
    _poll: Option<Timer>,
}

#[derive(Default)]
struct Controller {
    parts: RefCell<Option<Parts>>,
    is_changing: Cell<bool>,
    is_light: Cell<bool>,
}

define_class!(
    // SAFETY: `UIViewController` allows subclasses, and this has no `Drop`.
    #[unsafe(super(UIViewController))]
    #[thread_kind = MainThreadOnly]
    #[name = "SyrupController"]
    #[ivars = Controller]
    struct PhoneController;

    impl PhoneController {
        #[unsafe(method(viewDidLoad))]
        fn view_did_load(&self) {
            // SAFETY: the parent class has this method.
            let _: () = unsafe { msg_send![super(self), viewDidLoad] };
            contain(|| self.fill());
        }

        #[unsafe(method(viewDidLayoutSubviews))]
        fn view_did_layout_subviews(&self) {
            // SAFETY: the parent class has this method.
            let _: () = unsafe { msg_send![super(self), viewDidLayoutSubviews] };
            contain(|| self.place());
        }

        #[unsafe(method(toggleSettings:))]
        fn toggle_settings(&self, _button: &AnyObject) {
            contain(|| {
                if !self.hide_settings() {
                    self.show_settings();
                }
            });
        }

        #[unsafe(method(preferredStatusBarStyle))]
        fn preferred_status_bar_style(&self) -> UIStatusBarStyle {
            if self.ivars().is_light.get() {
                UIStatusBarStyle::DarkContent
            } else {
                UIStatusBarStyle::LightContent
            }
        }
    }
);

impl PhoneController {
    fn new(main: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(main).set_ivars(Controller::default());
        // SAFETY: this is the usual constructor of a view controller.
        unsafe { msg_send![super(this), init] }
    }

    fn fill(&self) {
        let main = self.mtm();
        let Some(root) = self.view() else {
            return;
        };
        root.setBackgroundColor(Some(&UIColor::blackColor()));
        self.setAdditionalSafeAreaInsets(UIEdgeInsets {
            top: BAR_HEIGHT,
            left: 0.0,
            bottom: 0.0,
            right: 0.0,
        });
        let title = UILabel::new(main);
        // SAFETY: a label takes every color and font.
        unsafe {
            title.setTextColor(Some(&UIColor::whiteColor()));
            title.setFont(Some(&UIFont::boldSystemFontOfSize(15.0)));
        }
        title.setNumberOfLines(0);
        let button = UIButton::buttonWithType(UIButtonType::System, main);
        // SAFETY: a button takes every color, and this controller has the method and outlives its
        // button.
        unsafe {
            button.setTintColor(Some(&UIColor::whiteColor()));
            button.addTarget_action_forControlEvents(
                Some(self),
                sel!(toggleSettings:),
                UIControlEvents::TouchUpInside,
            );
        }
        root.addSubview(&title);
        root.addSubview(&button);
        let mut parts = Parts {
            title,
            button,
            editor: None,
            settings: None,
            player: None,
            _poll: None,
        };
        let player = MAKE
            .get()
            .ok_or_else(|| "the app has no plugin".into())
            .and_then(|make| make());
        let shown = player.and_then(|player| {
            parts
                .title
                .setText(Some(&NSString::from_str(&player.title())));
            let editor = player.editor().ok_or("the plugin has no window")?;
            let host = Host {
                params: player.params(),
                controller: Some(Weak::from(self)),
            };
            let editor = editor_view(Session::with(editor), |_| Rc::new(host), || true)
                .ok_or("the window could not open")?;
            root.insertSubview_atIndex(&editor, 0);
            parts.editor = Some(editor);
            let controller = Weak::from(self);
            parts._poll = Some(Timer::start(DEVICE_INTERVAL, move || {
                if let Some(controller) = controller.load() {
                    controller.poll();
                }
            }));
            let needs_settings = player.needs_settings();
            parts.player = Some(player);
            Ok::<bool, PluginError>(needs_settings)
        });
        if let Err(error) = &shown {
            let text = format!("This app could not start: {error}");
            parts.title.setText(Some(&NSString::from_str(&text)));
            parts.button.setHidden(true);
        }
        self.ivars().parts.replace(Some(parts));
        self.show_button(false);
        if shown.unwrap_or(false) {
            self.show_settings();
        }
    }

    fn show_button(&self, is_open: bool) {
        let parts = self.ivars().parts.borrow();
        let Some(parts) = &*parts else {
            return;
        };
        let (image, title, label) = if is_open {
            (None, Some("Done"), "Close the settings")
        } else {
            (Some("gearshape"), None, "Audio and MIDI settings")
        };
        let image = image.and_then(|name| UIImage::systemImageNamed(&NSString::from_str(name)));
        let title = title.map(NSString::from_str);
        parts
            .button
            .setImage_forState(image.as_deref(), UIControlState::Normal);
        parts
            .button
            .setTitle_forState(title.as_deref(), UIControlState::Normal);
        let label = NSString::from_str(label);
        // SAFETY: every view has this property.
        let _: () = unsafe { msg_send![&*parts.button, setAccessibilityLabel: &*label] };
    }

    fn show_settings(&self) {
        let player = {
            let parts = self.ivars().parts.borrow();
            let parts = parts.as_ref().filter(|parts| parts.settings.is_none());
            parts.and_then(|parts| parts.player.clone())
        };
        let (Some(player), Some(root)) = (player, self.view()) else {
            return;
        };
        if self.ivars().is_changing.replace(true) {
            return;
        }
        // SAFETY: every view has this method, which closes the keyboard.
        let _: bool = unsafe { msg_send![&*root, endEditing: true] };
        let (editor, events) = player.settings();
        let host = ParamStore::new(Vec::new()).ok().map(|params| Host {
            params,
            controller: None,
        });
        let view =
            host.and_then(|host| editor_view(Session::with(editor), |_| Rc::new(host), || true));
        if let Some(view) = view {
            if let Some(parts) = &mut *self.ivars().parts.borrow_mut() {
                if let Some(editor) = &parts.editor {
                    editor.setHidden(true);
                }
                parts.settings = Some((view.clone(), events));
            }
            root.insertSubview_atIndex(&view, 0);
            self.place();
            self.show_button(true);
        }
        self.ivars().is_changing.set(false);
    }

    /// Returns `false` if the settings were not open.
    fn hide_settings(&self) -> bool {
        let settings = {
            let mut parts = self.ivars().parts.borrow_mut();
            parts.as_mut().and_then(|parts| {
                let settings = parts.settings.take()?;
                if let Some(editor) = &parts.editor {
                    editor.setHidden(false);
                }
                Some(settings)
            })
        };
        let Some((view, _)) = settings else {
            return false;
        };
        view.removeFromSuperview();
        self.place();
        self.show_button(false);
        true
    }

    fn poll(&self) {
        let (player, events) = {
            let parts = self.ivars().parts.borrow();
            let Some(parts) = &*parts else {
                return;
            };
            let events = parts.settings.as_ref().map(|(_, events)| events.clone());
            (parts.player.clone(), events)
        };
        if let Some(player) = player {
            player.poll(events.as_ref());
        }
    }

    fn save(&self) {
        let parts = self.ivars().parts.borrow();
        if let Some(player) = parts.as_ref().and_then(|parts| parts.player.as_ref()) {
            player.save();
        }
    }

    /// Makes the text at the top dark on light pages and light on dark ones.
    fn color(&self, parts: &Parts) {
        let settings = parts.settings.as_ref().map(|(view, _)| view);
        let shown = settings.or(parts.editor.as_ref());
        let Some(behind) = shown.and_then(|view| view.backgroundColor()) else {
            return;
        };
        let (mut white, mut alpha) = (0.0_f64, 0.0_f64);
        // SAFETY: both pointers are valid during the call.
        let is_known: bool =
            unsafe { msg_send![&*behind, getWhite: &mut white, alpha: &mut alpha] };
        let is_light = is_known && white > 0.5;
        if self.ivars().is_light.replace(is_light) == is_light {
            return;
        }
        let color = if is_light {
            UIColor::blackColor()
        } else {
            UIColor::whiteColor()
        };
        // SAFETY: a label and a button take every color.
        unsafe {
            parts.title.setTextColor(Some(&color));
            parts.button.setTintColor(Some(&color));
        }
        self.setNeedsStatusBarAppearanceUpdate();
    }

    /// Puts the bar below the notch. The editor lies behind it and keeps its page below the bar.
    fn place(&self) {
        let (Some(root), Ok(parts)) = (self.view(), self.ivars().parts.try_borrow()) else {
            return;
        };
        let Some(parts) = &*parts else {
            return;
        };
        self.color(parts);
        let (size, covered) = (root.bounds().size, root.safeAreaInsets());
        let bar_top = (covered.top - BAR_HEIGHT).max(0.0);
        let left = covered.left + 16.0;
        let right = size.width - covered.right - 8.0;
        let frame = |x: f64, y: f64, width: f64, height: f64| {
            CGRect::new(
                CGPoint::new(x, y),
                CGSize::new(width.max(0.0), height.max(0.0)),
            )
        };
        let title_height = if parts.editor.is_some() {
            BAR_HEIGHT
        } else {
            size.height / 2.0
        };
        parts.title.setFrame(frame(
            left,
            bar_top,
            right - BUTTON_WIDTH - left,
            title_height,
        ));
        parts.button.setFrame(frame(
            right - BUTTON_WIDTH,
            bar_top,
            BUTTON_WIDTH,
            BAR_HEIGHT,
        ));
        let settings = parts.settings.as_ref().map(|(view, _)| view);
        for view in parts.editor.iter().chain(settings) {
            view.setFrame(root.bounds());
        }
    }
}

define_class!(
    // SAFETY: `UIResponder` allows subclasses, and this has no `Drop`.
    #[unsafe(super(UIResponder))]
    #[thread_kind = MainThreadOnly]
    #[name = "SyrupApp"]
    struct PhoneApp;

    unsafe impl NSObjectProtocol for PhoneApp {}

    unsafe impl UIApplicationDelegate for PhoneApp {}
);

impl PhoneApp {
    fn class_of(_main: MainThreadMarker) -> &'static objc2::runtime::AnyClass {
        <Self as objc2::ClassType>::class()
    }
}

#[derive(Default)]
struct Scene {
    window: RefCell<Option<Retained<UIWindow>>>,
    controller: RefCell<Option<Retained<PhoneController>>>,
}

define_class!(
    // SAFETY: `UIResponder` allows subclasses, and this has no `Drop`.
    #[unsafe(super(UIResponder))]
    #[thread_kind = MainThreadOnly]
    #[name = "SyrupScene"]
    #[ivars = Scene]
    struct PhoneScene;

    impl PhoneScene {
        #[unsafe(method_id(init))]
        fn init(this: objc2::rc::Allocated<Self>) -> Retained<Self> {
            let this = this.set_ivars(Scene::default());
            // SAFETY: this is the usual constructor of the parent class.
            unsafe { msg_send![super(this), init] }
        }
    }

    unsafe impl NSObjectProtocol for PhoneScene {}

    unsafe impl UISceneDelegate for PhoneScene {
        #[unsafe(method(scene:willConnectToSession:options:))]
        fn connect(
            &self,
            scene: &UIScene,
            _session: &UISceneSession,
            _options: &UISceneConnectionOptions,
        ) {
            let Some(scene) = scene.downcast_ref::<UIWindowScene>() else {
                return;
            };
            let main = self.mtm();
            let window = UIWindow::initWithWindowScene(UIWindow::alloc(main), scene);
            let controller = PhoneController::new(main);
            window.setRootViewController(Some(&controller));
            window.makeKeyAndVisible();
            self.ivars().window.replace(Some(window));
            self.ivars().controller.replace(Some(controller));
        }

        #[unsafe(method(sceneDidEnterBackground:))]
        fn did_enter_background(&self, _scene: &UIScene) {
            if let Some(controller) = &*self.ivars().controller.borrow() {
                contain(|| controller.save());
            }
        }
    }

    unsafe impl UIWindowSceneDelegate for PhoneScene {}
);

impl PhoneScene {
    fn class_of(_main: MainThreadMarker) -> &'static objc2::runtime::AnyClass {
        <Self as objc2::ClassType>::class()
    }
}
