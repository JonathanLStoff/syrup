# Audio Thread Checks

Audio code must not allocate memory, wait for a lock or call the operating system. SYRUP has two checks for this.

## Memory: always on in debug builds

`export_plugin!` installs `GuardedAllocator` in debug builds. If your processor allocates or frees memory while it makes sound, SYRUP reports it once and keeps playing.

Check any other code yourself. The program needs the allocator too:

```rust
#[global_allocator]
static ALLOCATOR: syrup_rt::GuardedAllocator = syrup_rt::GuardedAllocator::system();

syrup_rt::assert_no_rt_allocs(|| processor.process(&mut block));
```

## Locks and system calls: Linux, macOS and iOS

The `sanitizer` feature adds [RealtimeSanitizer](https://clang.llvm.org/docs/RealtimeSanitizer.html). It also sees C and C++ code. It does nothing until you set `RTSAN_ENABLE` for the build:

```bash
RTSAN_ENABLE=1 cargo run --features standalone,syrup/sanitizer
```

The first build downloads the sanitizer library with `curl`. The program stops at the first problem and prints where it is. To see every problem, set `RTSAN_OPTIONS=halt_on_error=false`.

- Use it with the standalone app or a program of your own. A DAW loads plugins too late for the sanitizer to watch them.
- A lock that nobody else holds makes no system call, so it is not reported. Do not take one anyway.
- Windows has no RealtimeSanitizer. The memory check works there.
