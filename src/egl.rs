use std::ffi::{c_void, CString};
type Ptr = *mut c_void;
#[link(name = "libEGL.so.1", kind = "dylib", modifiers = "+verbatim")]
extern "C" {
    fn eglGetPlatformDisplay(platform: u32, native: Ptr, attrs: *const isize) -> Ptr;
    fn eglInitialize(d: Ptr, a: *mut i32, b: *mut i32) -> u32;
    fn eglBindAPI(api: u32) -> u32;
    fn eglChooseConfig(d: Ptr, a: *const i32, c: *mut Ptr, size: i32, n: *mut i32) -> u32;
    fn eglCreatePbufferSurface(d: Ptr, c: Ptr, a: *const i32) -> Ptr;
    fn eglCreateContext(d: Ptr, c: Ptr, share: Ptr, a: *const i32) -> Ptr;
    fn eglMakeCurrent(d: Ptr, s: Ptr, r: Ptr, c: Ptr) -> u32;
    fn eglGetProcAddress(name: *const i8) -> *const c_void;
}
// One surfaceless Mesa display and pbuffer per render process.
pub unsafe fn open(w: i32, h: i32) -> glow::Context {
    let nil = std::ptr::null_mut();
    let d = eglGetPlatformDisplay(0x31dd, nil, std::ptr::null());
    assert_ne!(
        eglInitialize(d, std::ptr::null_mut(), std::ptr::null_mut()),
        0,
        "Mesa EGL required"
    );
    assert_ne!(eglBindAPI(0x30a2), 0);
    let mut cfg = nil;
    let mut n = 0;
    eglChooseConfig(
        d,
        [
            0x3033, 1, 0x3040, 8, 0x3024, 8, 0x3023, 8, 0x3022, 8, 0x3025, 24, 0x3038,
        ]
        .as_ptr(),
        &mut cfg,
        1,
        &mut n,
    );
    assert_eq!(n, 1);
    let s = eglCreatePbufferSurface(d, cfg, [0x3057, w, 0x3056, h, 0x3038].as_ptr());
    let ctx = eglCreateContext(d, cfg, nil, [0x3098, 3, 0x30fb, 3, 0x3038].as_ptr());
    assert!(!s.is_null() && eglMakeCurrent(d, s, s, ctx) != 0);
    glow::Context::from_loader_function(|name| {
        eglGetProcAddress(CString::new(name).unwrap().as_ptr())
    })
}
