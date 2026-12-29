/// Threads that must finish together, so that the system runs them at the right time. Only Apple
/// systems have these, from macOS 11 and iOS 14.
///
/// A plugin with its own real-time threads joins them to the workgroup of the host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Workgroup(system::Group);

impl Workgroup {
    /// Takes an `os_workgroup_t` and keeps it alive. `None` if it is null or the system is too old.
    ///
    /// # Safety
    ///
    /// The pointer must be null or a live `os_workgroup_t`.
    #[cfg(target_vendor = "apple")]
    pub unsafe fn from_raw(pointer: *mut std::ffi::c_void) -> Option<Self> {
        // SAFETY: the caller promises the same.
        unsafe { system::Group::from_raw(pointer) }.map(Self)
    }

    /// Adds the current thread until the result is dropped. `None` if the thread is in a
    /// workgroup already or the workgroup has ended.
    pub fn join(&self) -> Option<JoinedWorkgroup> {
        system::Joined::new(&self.0).map(JoinedWorkgroup)
    }

    /// How many threads the system can run at once for this workgroup.
    pub fn max_threads(&self) -> usize {
        self.0.max_threads()
    }
}

/// Keeps the current thread in a [`Workgroup`].
#[derive(Debug)]
#[must_use = "the thread leaves the workgroup when this is dropped"]
pub struct JoinedWorkgroup(#[allow(dead_code)] system::Joined);

#[cfg(target_vendor = "apple")]
mod system {
    use std::ffi::{CStr, c_char, c_int, c_void};
    use std::marker::PhantomData;
    use std::ptr::{self, NonNull};
    use std::sync::OnceLock;

    /// `os_workgroup_join_token_opaque_s`
    #[repr(C)]
    #[derive(Debug)]
    struct Token {
        signature: u32,
        opaque: [u8; 36],
    }

    type Join = unsafe extern "C" fn(*mut c_void, *mut Token) -> c_int;
    type Leave = unsafe extern "C" fn(*mut c_void, *mut Token);
    type MaxThreads = unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int;

    unsafe extern "C" {
        fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
        fn os_retain(object: *mut c_void) -> *mut c_void;
        fn os_release(object: *mut c_void);
    }

    /// Systems older than macOS 11 lack these, and linking them would keep the plugin from loading.
    #[derive(Debug)]
    struct Functions {
        join: Join,
        leave: Leave,
        max_threads: MaxThreads,
    }

    fn functions() -> Option<&'static Functions> {
        static FUNCTIONS: OnceLock<Option<Functions>> = OnceLock::new();
        let find = |name: &CStr| {
            const DEFAULT: *mut c_void = ptr::without_provenance_mut(-2_isize as usize);
            // SAFETY: the name ends with a zero, and this handle searches every loaded library.
            NonNull::new(unsafe { dlsym(DEFAULT, name.as_ptr()) })
        };
        let load = || {
            // SAFETY: the types are those in <os/workgroup_object.h>.
            unsafe {
                Some(Functions {
                    join: std::mem::transmute::<NonNull<c_void>, Join>(find(c"os_workgroup_join")?),
                    leave: std::mem::transmute::<NonNull<c_void>, Leave>(find(
                        c"os_workgroup_leave",
                    )?),
                    max_threads: std::mem::transmute::<NonNull<c_void>, MaxThreads>(find(
                        c"os_workgroup_max_parallel_threads",
                    )?),
                })
            }
        };
        FUNCTIONS.get_or_init(load).as_ref()
    }

    #[derive(Debug, PartialEq, Eq)]
    pub(super) struct Group {
        pointer: NonNull<c_void>,
    }

    // SAFETY: the system allows calls on a workgroup from every thread.
    unsafe impl Send for Group {}
    // SAFETY: as for `Send`.
    unsafe impl Sync for Group {}

    impl Group {
        /// # Safety
        ///
        /// The pointer must be null or a live `os_workgroup_t`.
        pub(super) unsafe fn from_raw(pointer: *mut c_void) -> Option<Self> {
            let pointer = NonNull::new(pointer)?;
            functions()?;
            // SAFETY: the caller promises a live object, and `Drop` releases it again.
            unsafe { os_retain(pointer.as_ptr()) };
            Some(Self { pointer })
        }

        pub(super) fn max_threads(&self) -> usize {
            let Some(functions) = functions() else {
                return 1;
            };
            // SAFETY: the workgroup is alive, and the second argument may be null.
            let count = unsafe { (functions.max_threads)(self.pointer.as_ptr(), ptr::null_mut()) };
            usize::try_from(count).unwrap_or(1).max(1)
        }
    }

    impl Clone for Group {
        fn clone(&self) -> Self {
            // SAFETY: the workgroup is alive, and `Drop` releases it again.
            unsafe { os_retain(self.pointer.as_ptr()) };
            Self {
                pointer: self.pointer,
            }
        }
    }

    impl Drop for Group {
        fn drop(&mut self) {
            // SAFETY: this releases what `from_raw` or `clone` retained.
            unsafe { os_release(self.pointer.as_ptr()) };
        }
    }

    #[derive(Debug)]
    pub(super) struct Joined {
        group: Group,
        token: Token,
        thread_bound: PhantomData<*const ()>,
    }

    impl Joined {
        pub(super) fn new(group: &Group) -> Option<Self> {
            let mut token = Token {
                signature: 0,
                opaque: [0; 36],
            };
            // SAFETY: the workgroup is alive, and the token has the size that the system expects.
            let status = unsafe { (functions()?.join)(group.pointer.as_ptr(), &raw mut token) };
            (status == 0).then(|| Self {
                group: group.clone(),
                token,
                thread_bound: PhantomData,
            })
        }
    }

    impl Drop for Joined {
        fn drop(&mut self) {
            if let Some(functions) = functions() {
                // SAFETY: this thread joined with this token, because the type cannot be sent.
                unsafe { (functions.leave)(self.group.pointer.as_ptr(), &raw mut self.token) };
            }
        }
    }
}

#[cfg(not(target_vendor = "apple"))]
mod system {
    use std::convert::Infallible;
    use std::marker::PhantomData;

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub(super) struct Group(Infallible);

    impl Group {
        pub(super) fn max_threads(&self) -> usize {
            match self.0 {}
        }
    }

    #[derive(Debug)]
    pub(super) struct Joined {
        _never: Infallible,
        _thread_bound: PhantomData<*const ()>,
    }

    impl Joined {
        pub(super) fn new(group: &Group) -> Option<Self> {
            match group.0 {}
        }
    }
}
