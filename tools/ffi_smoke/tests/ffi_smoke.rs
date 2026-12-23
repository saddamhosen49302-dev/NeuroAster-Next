use aster_ffi_smoke::{
    aster_handle_add, aster_handle_free, aster_handle_new, aster_handle_panic_guard, AsterHandle,
    AsterStatus,
};
use std::ptr;

#[test]
fn c_abi_opaque_handle_and_panic_guard_smoke() {
    let mut handle: *mut AsterHandle = ptr::null_mut();
    let mut out_val: u32 = 0;

    assert_eq!(aster_handle_new(10, ptr::null_mut()), AsterStatus::ErrNull);
    assert_eq!(aster_handle_new(10, &mut handle), AsterStatus::Ok);
    assert!(!handle.is_null());

    assert_eq!(aster_handle_add(handle, 5, &mut out_val), AsterStatus::Ok);
    assert_eq!(out_val, 15);

    assert_eq!(aster_handle_panic_guard(handle), AsterStatus::ErrPanic);

    aster_handle_free(handle);
    aster_handle_free(ptr::null_mut());
}