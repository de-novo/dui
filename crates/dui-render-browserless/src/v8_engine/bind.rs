//! Small conversions between Rust values and V8 values, shared by the host functions.

pub(super) fn string<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    text: &str,
) -> v8::Local<'s, v8::String> {
    v8::String::new(scope, text).unwrap_or_else(|| v8::String::empty(scope))
}

pub(super) fn text(scope: &mut v8::PinScope<'_, '_>, value: v8::Local<'_, v8::Value>) -> String {
    value.to_rust_string_lossy(scope)
}

/// The kinds of error a host function throws, as the language names them.
#[derive(Clone, Copy)]
pub(super) enum Thrown {
    Error,
    Type,
    Range,
}

/// Throws an error of `kind`; `code` becomes its `code` property, as Node's errors have one.
pub(super) fn throw(
    scope: &mut v8::PinScope<'_, '_>,
    kind: Thrown,
    message: &str,
    code: Option<&str>,
) {
    let message = string(scope, message);
    let error = match kind {
        Thrown::Error => v8::Exception::error(scope, message),
        Thrown::Type => v8::Exception::type_error(scope, message),
        Thrown::Range => v8::Exception::range_error(scope, message),
    };
    if let (Some(code), Ok(object)) = (code, v8::Local::<v8::Object>::try_from(error)) {
        let key = string(scope, "code");
        let value = string(scope, code);
        object.set(scope, key.into(), value.into());
    }
    scope.throw_exception(error);
}

/// Sets `object[name]` to a host function. V8 needs each callback as its own function item, so
/// this is generic, not a function pointer.
pub(super) fn set_function(
    scope: &mut v8::PinScope<'_, '_>,
    object: v8::Local<'_, v8::Object>,
    name: &str,
    callback: impl v8::MapFnTo<v8::FunctionCallback>,
) {
    let key = string(scope, name);
    if let Some(function) = v8::Function::new(scope, callback) {
        function.set_name(key);
        object.set(scope, key.into(), function.into());
    }
}

pub(super) fn set_value(
    scope: &mut v8::PinScope<'_, '_>,
    object: v8::Local<'_, v8::Object>,
    name: &str,
    value: v8::Local<'_, v8::Value>,
) {
    let key = string(scope, name);
    object.set(scope, key.into(), value);
}

/// The bytes of a typed array, a data view or an array buffer.
pub(super) fn bytes_of(value: v8::Local<'_, v8::Value>) -> Option<Vec<u8>> {
    if let Ok(view) = v8::Local::<v8::ArrayBufferView>::try_from(value) {
        let mut bytes = vec![0; view.byte_length()];
        let copied = view.copy_contents(&mut bytes);
        bytes.truncate(copied);
        return Some(bytes);
    }
    let buffer = v8::Local::<v8::ArrayBuffer>::try_from(value).ok()?;
    let store = buffer.get_backing_store();
    Some(store.iter().map(std::cell::Cell::get).collect())
}

pub(super) fn uint8_array<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    bytes: Vec<u8>,
) -> Option<v8::Local<'s, v8::Uint8Array>> {
    let length = bytes.len();
    let store = v8::ArrayBuffer::new_backing_store_from_vec(bytes).make_shared();
    let buffer = v8::ArrayBuffer::with_backing_store(scope, &store);
    v8::Uint8Array::new(scope, buffer, 0, length)
}

pub(super) fn number(value: v8::Local<'_, v8::Value>) -> Option<f64> {
    v8::Local::<v8::Number>::try_from(value)
        .ok()
        .map(|number| number.value())
}

/// A non-negative whole number argument, as an index or an id.
pub(super) fn whole(value: v8::Local<'_, v8::Value>) -> Option<u64> {
    let number = number(value)?;
    (number.is_finite() && number >= 0.0 && number.fract() == 0.0).then_some(number as u64)
}
