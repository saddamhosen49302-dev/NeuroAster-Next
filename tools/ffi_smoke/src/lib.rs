use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr;

#[repr(C)]
pub struct AsterHandle {
    value: u32,
}

#[repr(C)]
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum AsterStatus {
    Ok = 0,
    ErrNull = 1,
    ErrPanic = 2,
}

#[no_mangle]
pub extern "C" fn aster_handle_new(seed: u32, out_handle: *mut *mut AsterHandle) -> AsterStatus {
    if out_handle.is_null() {
        return AsterStatus::ErrNull;
    }
    let res = catch_unwind(|| {
        let boxed = Box::new(AsterHandle { value: seed });
        Box::into_raw(boxed)
    });
    match res {
        Ok(raw) => {
            unsafe { ptr::write(out_handle, raw) };
            AsterStatus::Ok
        }
        Err(_) => AsterStatus::ErrPanic,
    }
}

#[no_mangle]
pub extern "C" fn aster_handle_add(
    handle: *mut AsterHandle,
    delta: u32,
    out_value: *mut u32,
) -> AsterStatus {
    if handle.is_null() || out_value.is_null() {
        return AsterStatus::ErrNull;
    }
    let res = catch_unwind(AssertUnwindSafe(|| {
        let h = unsafe { &mut *handle };
        h.value = h.value.wrapping_add(delta);
        h.value
    }));
    match res {
        Ok(val) => {
            unsafe { ptr::write(out_value, val) };
            AsterStatus::Ok
        }
        Err(_) => AsterStatus::ErrPanic,
    }
}

#[no_mangle]
pub extern "C" fn aster_handle_panic_guard(handle: *mut AsterHandle) -> AsterStatus {
    if handle.is_null() {
        return AsterStatus::ErrNull;
    }
    let res = catch_unwind(AssertUnwindSafe(|| {
        let _h = unsafe { &mut *handle };
        panic!("simulated FFI panic");
    }));
    match res {
        Ok(()) => AsterStatus::Ok,
        Err(_) => AsterStatus::ErrPanic,
    }
}

#[no_mangle]
pub extern "C" fn aster_handle_free(handle: *mut AsterHandle) {
    if !handle.is_null() {
        unsafe { drop(Box::from_raw(handle)) };
    }
}