//! Wire-level checks for `AbiValue` that complement the C header test.
//!
//! `datacode_abi` forbids unsafe code, so the discriminant read lives here in
//! the SDK's test suite. The tag is the first 4 bytes of the `#[repr(C)]` enum
//! (a C `int`) on every supported target.
#![allow(unsafe_code)]

use datacode_sdk::abi::AbiValue;

fn tag(value: &AbiValue) -> i32 {
    // SAFETY: every `AbiValue` is at least 4 bytes and the tag is the first
    // field of the `#[repr(C)]` enum. Reading 4 initialized bytes as an i32 is
    // valid; no alignment assumption beyond the value's own alignment is made.
    let bytes = unsafe { std::slice::from_raw_parts(value as *const AbiValue as *const u8, 4) };
    i32::from_ne_bytes(bytes.try_into().expect("4 bytes"))
}

#[test]
fn value_tags_match_include_datacode_h() {
    assert_eq!(tag(&AbiValue::Int(0)), 0);
    assert_eq!(tag(&AbiValue::Float(0.0)), 1);
    assert_eq!(tag(&AbiValue::Bool(false)), 2);
    assert_eq!(tag(&AbiValue::Str(std::ptr::null())), 3);
    assert_eq!(tag(&AbiValue::Null), 4);
    assert_eq!(tag(&AbiValue::Array(std::ptr::null_mut(), 0)), 5);
    assert_eq!(tag(&AbiValue::Object(std::ptr::null_mut())), 6);
    assert_eq!(tag(&AbiValue::PluginOpaque { tag: 0, id: 0 }), 7);
    assert_eq!(
        tag(&AbiValue::Table {
            headers: std::ptr::null_mut(),
            headers_len: 0,
            cells: std::ptr::null_mut(),
            rows: 0,
            cols: 0,
        }),
        8
    );
    assert_eq!(
        tag(&AbiValue::Bytes {
            ptr: std::ptr::null(),
            len: 0,
        }),
        9
    );
    assert_eq!(
        tag(&AbiValue::Date {
            secs: 0,
            nanos: 0,
            offset_secs: 0,
        }),
        10
    );
    assert_eq!(tag(&AbiValue::Duration { secs: 0, nanos: 0 }), 11);
    assert_eq!(tag(&AbiValue::Json(std::ptr::null())), 12);
}
