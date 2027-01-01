// SPDX-License-Identifier: AGPL-3.0-only
//! Tells screen readers what each painted control is, its state and how to use it (Microsoft
//! UI Automation). Loaded only when a screen reader asks: normally it costs no memory.
//!
//! The objects hold nothing but a window handle. Calls arrive on other threads, so they only
//! read the window's own memory and post messages.
use crate::{
    panel::{peek, press, slide},
    settings::{LIMIT_MAX, LIMIT_MIN},
    view::Control,
    wide,
};
use std::{
    ffi::c_void,
    mem::transmute,
    ptr::{null_mut, read},
    sync::atomic::{AtomicU32, AtomicUsize, Ordering::*},
};
use windows_sys::{
    core::{GUID, HRESULT},
    Win32::{Foundation::*, System::LibraryLoader::*, UI::WindowsAndMessaging::*},
};

const UNKNOWN: GUID = GUID::from_u128(0x00000000_0000_0000_c000_000000000046);
const SIMPLE: GUID = GUID::from_u128(0xd6dd68d1_86fd_4332_8666_9abedea2d24c);
const INVOKE: GUID = GUID::from_u128(0x54fcb24b_e18e_47a2_b4d3_eccbe77599a2);
const TOGGLE: GUID = GUID::from_u128(0x56d00bd0_c4f4_433c_a836_1a52a57e0892);
const RANGE: GUID = GUID::from_u128(0x36dc7aef_33e6_4691_afe1_2be7274b3d33);

const CONTROL_TYPE: i32 = 30003;
const NAME: i32 = 30005;
const FOCUSABLE: i32 = 30009;
const RANGE_VALUE: i32 = 30047;
const TOGGLE_STATE: i32 = 30086;

/// The start of a VARIANT, padded to its size on 64 bits.
#[repr(C)]
#[derive(Clone, Copy)]
struct Variant {
    kind: u16,
    reserved: [u16; 3],
    value: u64,
    more: u64,
}
impl Variant {
    fn new(kind: u16, value: u64) -> Self {
        Self { kind, reserved: [0; 3], value, more: 0 }
    }
    fn number(n: i32) -> Self {
        Self::new(3, n as u32 as u64)
    }
    fn yes_no(b: bool) -> Self {
        Self::new(11, if b { 0xFFFF } else { 0 })
    }
}

#[repr(C)]
struct Object {
    table: *const c_void,
    count: AtomicU32,
    id: GUID,
    window: HWND,
}
type This = *mut Object;
type Out<T> = *mut T;

fn create(table: *const c_void, id: GUID, window: HWND) -> *mut c_void {
    Box::into_raw(Box::new(Object { table, count: AtomicU32::new(1), id, window })).cast()
}

unsafe extern "system" fn query(this: This, id: *const GUID, out: Out<*mut c_void>) -> HRESULT {
    let key = |g: &GUID| (g.data1, g.data2, g.data3, g.data4);
    let id = key(&read(id));
    if id != key(&UNKNOWN) && id != key(&(*this).id) {
        *out = null_mut();
        return E_NOINTERFACE;
    }
    add(this);
    *out = this.cast();
    S_OK
}
unsafe extern "system" fn add(this: This) -> u32 {
    (*this).count.fetch_add(1, Relaxed) + 1
}
unsafe extern "system" fn release(this: This) -> u32 {
    let left = (*this).count.fetch_sub(1, AcqRel) - 1;
    if left == 0 {
        drop(Box::from_raw(this));
    }
    left
}

type Query = unsafe extern "system" fn(This, *const GUID, Out<*mut c_void>) -> HRESULT;
type Count = unsafe extern "system" fn(This) -> u32;
type Do = unsafe extern "system" fn(This) -> HRESULT;
type Get<T> = unsafe extern "system" fn(This, Out<T>) -> HRESULT;
type Ask<T> = unsafe extern "system" fn(This, i32, Out<T>) -> HRESULT;

#[repr(C)]
struct SimpleTable(Query, Count, Count, Get<i32>, Ask<*mut c_void>, Ask<Variant>, Get<*mut c_void>);
#[repr(C)]
struct InvokeTable(Query, Count, Count, Do);
#[repr(C)]
struct ToggleTable(Query, Count, Count, Do, Get<i32>);
#[repr(C)]
struct RangeTable(
    Query,
    Count,
    Count,
    unsafe extern "system" fn(This, f64) -> HRESULT,
    Get<f64>,
    Get<BOOL>,
    Get<f64>,
    Get<f64>,
    Get<f64>,
    Get<f64>,
);

static SIMPLE_TABLE: SimpleTable =
    SimpleTable(query, add, release, options, pattern, property, host);
static INVOKE_TABLE: InvokeTable = InvokeTable(query, add, release, click);
static TOGGLE_TABLE: ToggleTable = ToggleTable(query, add, release, click, state);
static RANGE_TABLE: RangeTable =
    RangeTable(query, add, release, set, position, writable, maximum, minimum, large, small);

unsafe extern "system" fn options(_: This, out: Out<i32>) -> HRESULT {
    *out = 1; // ProviderOptions_ServerSideProvider
    S_OK
}
unsafe extern "system" fn pattern(this: This, id: i32, out: Out<*mut c_void>) -> HRESULT {
    let window = (*this).window;
    fn table<T>(t: &'static T) -> *const c_void {
        (t as *const T).cast()
    }
    *out = match (id, peek(window).0) {
        (10000, Control::Button) => create(table(&INVOKE_TABLE), INVOKE, window),
        (10015, Control::Check) => create(table(&TOGGLE_TABLE), TOGGLE, window),
        (10003, Control::Slider) => create(table(&RANGE_TABLE), RANGE, window),
        _ => null_mut(),
    };
    S_OK
}
unsafe extern "system" fn property(this: This, id: i32, out: Out<Variant>) -> HRESULT {
    let window = (*this).window;
    let kind = peek(window).0;
    *out = match id {
        CONTROL_TYPE => Variant::number(match kind {
            Control::Label => 50020,
            Control::Button => 50000,
            Control::Check => 50002,
            Control::Slider => 50015,
            Control::Edit => 50004,
        }),
        NAME => {
            let mut text = [0u16; 256];
            let n = GetWindowTextW(window, text.as_mut_ptr(), 256);
            match function("oleaut32.dll", c"SysAllocStringLen") {
                Some(f) => {
                    let new: unsafe extern "system" fn(*const u16, u32) -> *mut u16 = transmute(f);
                    Variant::new(8, new(text.as_ptr(), n as u32) as u64)
                }
                None => Variant::new(0, 0),
            }
        }
        FOCUSABLE => Variant::yes_no(kind != Control::Label),
        _ => Variant::new(0, 0),
    };
    S_OK
}
unsafe extern "system" fn host(this: This, out: Out<*mut c_void>) -> HRESULT {
    *out = null_mut();
    let Some(f) = core(c"UiaHostProviderFromHwnd") else { return E_FAIL };
    let f: unsafe extern "system" fn(HWND, Out<*mut c_void>) -> HRESULT = transmute(f);
    f((*this).window, out)
}
unsafe extern "system" fn click(this: This) -> HRESULT {
    press((*this).window);
    S_OK
}
unsafe extern "system" fn state(this: This, out: Out<i32>) -> HRESULT {
    *out = peek((*this).window).1;
    S_OK
}
unsafe extern "system" fn set(this: This, value: f64) -> HRESULT {
    if !(LIMIT_MIN as f64..=LIMIT_MAX as f64).contains(&value) {
        return E_INVALIDARG;
    }
    slide((*this).window, value.round() as i32);
    S_OK
}
unsafe extern "system" fn position(this: This, out: Out<f64>) -> HRESULT {
    *out = peek((*this).window).1 as f64;
    S_OK
}
unsafe extern "system" fn writable(_: This, out: Out<BOOL>) -> HRESULT {
    *out = 0; // IsReadOnly
    S_OK
}
unsafe extern "system" fn maximum(_: This, out: Out<f64>) -> HRESULT {
    *out = LIMIT_MAX as f64;
    S_OK
}
unsafe extern "system" fn minimum(_: This, out: Out<f64>) -> HRESULT {
    *out = LIMIT_MIN as f64;
    S_OK
}
unsafe extern "system" fn large(_: This, out: Out<f64>) -> HRESULT {
    *out = 5.;
    S_OK
}
unsafe extern "system" fn small(_: This, out: Out<f64>) -> HRESULT {
    *out = 1.;
    S_OK
}

type Function = unsafe extern "system" fn() -> isize;

unsafe fn function(library: &str, name: &std::ffi::CStr) -> Option<Function> {
    let library = LoadLibraryExW(wide(library).as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
    if library.is_null() {
        return None;
    }
    GetProcAddress(library, name.as_ptr().cast())
}

/// UIAutomationCore, once a screen reader made it necessary.
static CORE: AtomicUsize = AtomicUsize::new(0);

unsafe fn core(name: &std::ffi::CStr) -> Option<Function> {
    let library = CORE.load(Acquire) as HMODULE;
    if library.is_null() {
        return None;
    }
    GetProcAddress(library, name.as_ptr().cast())
}

/// Answer to WM_GETOBJECT with UiaRootObjectId.
pub unsafe fn answer(window: HWND, w: WPARAM, l: LPARAM) -> LRESULT {
    if CORE.load(Acquire) == 0 {
        let name = wide("UIAutomationCore.dll");
        let library = LoadLibraryExW(name.as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        CORE.store(library as usize, Release);
    }
    let Some(f) = core(c"UiaReturnRawElementProvider") else {
        return DefWindowProcW(window, WM_GETOBJECT, w, l);
    };
    let f: unsafe extern "system" fn(HWND, WPARAM, LPARAM, *mut c_void) -> LRESULT = transmute(f);
    let me = create((&raw const SIMPLE_TABLE).cast(), SIMPLE, window);
    let result = f(window, w, l, me);
    release(me.cast());
    result
}

/// Lets go of what UI Automation keeps about a window that is going away.
pub unsafe fn forget(window: HWND) {
    if let Some(f) = core(c"UiaReturnRawElementProvider") {
        let f: unsafe extern "system" fn(HWND, WPARAM, LPARAM, *mut c_void) -> LRESULT =
            transmute(f);
        f(window, 0, 0, null_mut());
    }
}

/// Announces a new state or slider position.
pub unsafe fn changed(window: HWND, old: i32, new: i32) {
    let Some(f) = core(c"UiaRaiseAutomationPropertyChangedEvent") else { return };
    let f: unsafe extern "system" fn(*mut c_void, i32, Variant, Variant) -> HRESULT = transmute(f);
    let (id, value): (i32, fn(i32) -> Variant) = match peek(window).0 {
        Control::Check => (TOGGLE_STATE, Variant::number),
        Control::Slider => (RANGE_VALUE, |v| Variant::new(5, (v as f64).to_bits())),
        _ => return,
    };
    let me = create((&raw const SIMPLE_TABLE).cast(), SIMPLE, window);
    f(me, id, value(old), value(new));
    release(me.cast());
}
