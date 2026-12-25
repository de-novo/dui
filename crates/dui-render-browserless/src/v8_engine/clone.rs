//! `structuredClone` through V8's own serializer, the one Node's uses: the value is written to
//! bytes and read back in the current context. What the serializer cannot clone throws an error
//! named `DataCloneError`.

use super::bind::{set_function, string};
use v8::{ValueDeserializerHelper as _, ValueSerializerHelper as _};

struct Writer;

impl v8::ValueSerializerImpl for Writer {
    fn throw_data_clone_error<'s>(
        &self,
        scope: &mut v8::PinScope<'s, '_>,
        message: v8::Local<'s, v8::String>,
    ) {
        let error = v8::Exception::error(scope, message);
        if let Ok(object) = v8::Local::<v8::Object>::try_from(error) {
            let key = string(scope, "name");
            let name = string(scope, "DataCloneError");
            object.set(scope, key.into(), name.into());
        }
        scope.throw_exception(error);
    }
}

struct Reader;

impl v8::ValueDeserializerImpl for Reader {}

/// `structuredClone(value)`: a deep copy of `value`, or the serializer's error.
fn structured_clone<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue<'s>,
) {
    let context = scope.get_current_context();
    let bytes = {
        let writer = v8::ValueSerializer::new(scope, Box::new(Writer));
        writer.write_header();
        if writer.write_value(context, args.get(0)) != Some(true) {
            return;
        }
        writer.release()
    };
    let reader = v8::ValueDeserializer::new(scope, Box::new(Reader), &bytes);
    if reader.read_header(context) != Some(true) {
        return;
    }
    if let Some(value) = reader.read_value(context) {
        rv.set(value);
    }
}

pub(super) fn install(scope: &mut v8::PinScope<'_, '_>, object: v8::Local<'_, v8::Object>) {
    set_function(scope, object, "structuredClone", structured_clone);
}
