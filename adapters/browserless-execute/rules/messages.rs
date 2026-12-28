//! Worker message boundaries. The ECMAScript engine owns the actual graph,
//! iterator and backing stores. Decide Web IDL overloads, serialization and
//! Error fields here, before transferring an ArrayBuffer can detach it.
//! https://html.spec.whatwg.org/multipage/structured-data.html
//! https://webidl.spec.whatwg.org/#es-overloads

use super::protocol::protocol;

protocol! {
    POST = 0, CLONE = 1, METHOD = 2, MEMBER = 3, SEQUENCE = 4,
    OPEN = 5, READ_NEXT = 6, NEXT = 7, DONE = 8, ITEM = 9,
    SAVE = 10, FINISH = 11, TYPE_ERROR = 12, DATA_ERROR = 13,
    VALIDATE = 14, SERIALIZE = 15,

    UNDEFINED = 0, NULL = 1, OBJECT = 2, CALLABLE = 3, PRIMITIVE = 4, TRUE = 5,
    BUFFER = 6, DUPLICATE = 7, NATIVE = 8, RECORD = 9, ARRAY = 10,
    MAP = 11, SET = 12, BLOB = 13, FILE = 14, EXCEPTION = 15,
    PLATFORM = 16, UNCLONEABLE = 17,

    COPY = 18, PROPERTIES = 19, INDEXED = 20, ENTRIES = 21, VALUES = 22,
    BYTES = 23, NAMED_BYTES = 24, DOM_ERROR = 25,
    ERROR = 26, READ_NAME = 27, EMPTY = 28,
    MESSAGE = 29, CAUSE = 30, DATA = 31, ACCESSOR = 32,
    STRINGIFY = 33, SUBGRAPH = 34, STACK = 35,
    TRANSFERRED = 36, DEFER = 37, STRING = 38, SET_NAME = 39, OTHER = 40,
    WINDOW_CLONE = 41, READABLE = 42, WRITABLE = 43, TRANSFORM = 44,
    SAVE_STREAM = 45, CHECK_STREAM = 46, CHECK_READABLE = 47, CHECK_WRITABLE = 48,
    CHECK_TRANSFORM = 49, UNLOCKED = 50, LOCKED = 51,
    WINDOW_SERIALIZE = 52, SHARED_STORE = 53, MODULE = 54, KEEP_HANDLE = 55,
    FILE_LIST = 56, FILE_ENTRIES = 57,
    KEY = 58, COPY_HOST = 59,
}

pub fn step(state: u32, kind: u32) -> u32 {
    let object = matches!(kind, OBJECT | CALLABLE);
    match (state, kind) {
        (POST | CLONE, NULL | UNDEFINED) | (MEMBER, UNDEFINED) => FINISH,
        (POST, _) if object => METHOD,
        (CLONE, _) if object => MEMBER,
        (METHOD, NULL | UNDEFINED) => MEMBER,
        (METHOD | SEQUENCE, CALLABLE) => OPEN,
        (MEMBER, _) if object => SEQUENCE,
        (OPEN, _) if object => READ_NEXT,
        (READ_NEXT, CALLABLE) => NEXT,
        (NEXT, _) if object => DONE,
        (DONE, TRUE) => FINISH,
        (DONE, PRIMITIVE) => ITEM,
        (ITEM, _) if object => SAVE,
        (SAVE, _) if object => NEXT,
        // Check duplicate or nontransferable entries only after completing
        // the observable conversion of sequence<object>.
        (VALIDATE | WINDOW_CLONE, BUFFER) => FINISH,
        // Window has the live stream implementation at both ends. Worker
        // messages must not consume an object the receiver cannot restore.
        (WINDOW_CLONE, READABLE | WRITABLE | TRANSFORM) => SAVE_STREAM,
        (VALIDATE | WINDOW_CLONE, _) => DATA_ERROR,
        // Getter evaluation can lock a stream after list conversion.
        // Check both ends of a transform before committing the whole list.
        (CHECK_STREAM, READABLE) => CHECK_READABLE,
        (CHECK_STREAM, WRITABLE) | (CHECK_TRANSFORM, UNLOCKED) => CHECK_WRITABLE,
        (CHECK_STREAM, TRANSFORM) => CHECK_TRANSFORM,
        (CHECK_READABLE | CHECK_WRITABLE, UNLOCKED) => FINISH,
        (CHECK_STREAM | CHECK_TRANSFORM | CHECK_READABLE | CHECK_WRITABLE, _) => DATA_ERROR,
        // Native structured clone keeps backing stores and compiled code.
        // Workers do not accept shared memory from a Window message.
        (WINDOW_SERIALIZE, SHARED_STORE) | (SERIALIZE, MODULE) => KEEP_HANDLE,
        // The host owns opaque key handles. They are copied, never transferred.
        (SERIALIZE, KEY) => COPY_HOST,
        (WINDOW_SERIALIZE, _) => step(SERIALIZE, kind),
        // Snapshot native values at first visit. Let the engine check empty
        // objects for hidden slots (e.g. WeakRef) without reading any fields.
        (SERIALIZE, NATIVE | EMPTY) => COPY,
        // Defer transferred buffers and their views until the final graph.
        // The engine can then validate earlier copies and any intervening
        // resize before detaching even one buffer.
        (SERIALIZE, TRANSFERRED) => DEFER,
        (SERIALIZE, ERROR) => READ_NAME,
        (SERIALIZE, RECORD) => PROPERTIES,
        (SERIALIZE, ARRAY) => INDEXED,
        (SERIALIZE, MAP) => ENTRIES,
        (SERIALIZE, SET) => VALUES,
        // The native serializer cannot see the private data of DOM wrappers.
        // Never fall back to an empty record for a platform object.
        (SERIALIZE, BLOB) => BYTES,
        (SERIALIZE, FILE) => NAMED_BYTES,
        // Each entry is a sub-serialization in the original memory map.
        // File API §5. Do not enumerate properties on the live wrapper.
        (SERIALIZE, FILE_LIST) => FILE_ENTRIES,
        (SERIALIZE, EXCEPTION) => DOM_ERROR,
        (SERIALIZE, _) => DATA_ERROR,
        // Read name before converting the message. The engine normalizes
        // standard Error names. Never coerce an object supplied as name.
        (READ_NAME, STRING) => SET_NAME,
        (READ_NAME, OTHER) | (SET_NAME, UNDEFINED) => MESSAGE,
        // Only own data descriptors participate. A cause must be visited
        // through the same memory map after capturing the stack.
        (MESSAGE, DATA) => STRINGIFY,
        (MESSAGE, ACCESSOR | UNDEFINED) | (STRINGIFY, UNDEFINED) => STACK,
        (STACK, UNDEFINED) => CAUSE,
        (CAUSE, DATA) => SUBGRAPH,
        (CAUSE, ACCESSOR | UNDEFINED) | (SUBGRAPH, UNDEFINED) => FINISH,
        _ => TYPE_ERROR,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_handles_preserve_their_native_identity_without_becoming_transferable() {
        assert_eq!(step(WINDOW_SERIALIZE, SHARED_STORE), KEEP_HANDLE);
        assert_eq!(step(SERIALIZE, SHARED_STORE), DATA_ERROR);
        for scope in [WINDOW_SERIALIZE, SERIALIZE] {
            assert_eq!(step(scope, MODULE), KEEP_HANDLE);
            assert_eq!(step(scope, FILE), NAMED_BYTES);
            assert_eq!(step(scope, FILE_LIST), FILE_ENTRIES);
            assert_eq!(step(scope, KEY), COPY_HOST);
            assert_eq!(step(scope, NATIVE), COPY);
        }
        for scope in [WINDOW_CLONE, VALIDATE] {
            assert_eq!(step(scope, SHARED_STORE), DATA_ERROR);
            assert_eq!(step(scope, MODULE), DATA_ERROR);
            assert_eq!(step(scope, FILE_LIST), DATA_ERROR);
            assert_eq!(step(scope, KEY), DATA_ERROR);
        }
    }

    #[test]
    fn post_message_resolves_the_iterable_before_the_options_dictionary() {
        for input in [OBJECT, CALLABLE] {
            assert_eq!(step(POST, input), METHOD);
            assert_eq!(step(CLONE, input), MEMBER);
            assert_eq!(step(MEMBER, input), SEQUENCE);
        }
        for input in [NULL, UNDEFINED] {
            assert_eq!(step(POST, input), FINISH);
            assert_eq!(step(METHOD, input), MEMBER);
            assert_eq!(step(SEQUENCE, input), TYPE_ERROR);
        }
        assert_eq!(step(MEMBER, UNDEFINED), FINISH);
        assert_eq!(step(MEMBER, NULL), TYPE_ERROR);
        assert_eq!(step(METHOD, PRIMITIVE), TYPE_ERROR);
        assert_eq!(step(POST, PRIMITIVE), TYPE_ERROR);
        assert_eq!(step(CLONE, PRIMITIVE), TYPE_ERROR);
    }

    #[test]
    fn finish_the_sequence_before_transfer_and_stop_before_reading_a_done_value() {
        let mut state = METHOD;
        for (input, expected) in [
            (CALLABLE, OPEN),
            (OBJECT, READ_NEXT),
            (CALLABLE, NEXT),
            (OBJECT, DONE),
            (PRIMITIVE, ITEM),
            (OBJECT, SAVE),
            (OBJECT, NEXT),
            (OBJECT, DONE),
            (TRUE, FINISH),
        ] {
            state = step(state, input);
            assert_eq!(state, expected);
        }
        for state in [OPEN, READ_NEXT, NEXT, ITEM, SAVE] {
            assert_eq!(step(state, PRIMITIVE), TYPE_ERROR);
        }
        assert_eq!(step(VALIDATE, BUFFER), FINISH);
        for input in [DUPLICATE, PLATFORM, NATIVE, OBJECT, u32::MAX] {
            assert_eq!(step(VALIDATE, input), DATA_ERROR);
        }
    }

    #[test]
    fn validate_window_transfers_again_after_getters() {
        for invalid in [DUPLICATE, PLATFORM, FILE, NATIVE, OBJECT, u32::MAX] {
            assert_eq!(step(WINDOW_CLONE, invalid), DATA_ERROR);
        }
        assert_eq!(step(WINDOW_CLONE, BUFFER), FINISH);
        for (kind, check) in [
            (READABLE, CHECK_READABLE),
            (WRITABLE, CHECK_WRITABLE),
            (TRANSFORM, CHECK_TRANSFORM),
        ] {
            assert_eq!(step(WINDOW_CLONE, kind), SAVE_STREAM);
            assert_eq!(step(VALIDATE, kind), DATA_ERROR);
            assert_eq!(step(SERIALIZE, kind), DATA_ERROR);
            assert_eq!(step(CHECK_STREAM, kind), check);
            for invalid in [DUPLICATE, LOCKED, PLATFORM, u32::MAX] {
                assert_eq!(step(check, invalid), DATA_ERROR);
            }
        }
        assert_eq!(step(CHECK_READABLE, UNLOCKED), FINISH);
        assert_eq!(step(CHECK_TRANSFORM, UNLOCKED), CHECK_WRITABLE);
        assert_eq!(step(CHECK_WRITABLE, UNLOCKED), FINISH);
    }

    #[test]
    fn distinguish_platform_data_from_ordinary_enumerable_properties() {
        for (kind, expected) in [
            (NATIVE, COPY),
            (EMPTY, COPY),
            (TRANSFERRED, DEFER),
            (ERROR, READ_NAME),
            (RECORD, PROPERTIES),
            (ARRAY, INDEXED),
            (MAP, ENTRIES),
            (SET, VALUES),
            (BLOB, BYTES),
            (FILE, NAMED_BYTES),
            (EXCEPTION, DOM_ERROR),
            (PLATFORM, DATA_ERROR),
            (UNCLONEABLE, DATA_ERROR),
            (u32::MAX, DATA_ERROR),
        ] {
            assert_eq!(step(SERIALIZE, kind), expected);
        }
        assert_eq!(step(u32::MAX, OBJECT), TYPE_ERROR);
    }

    #[test]
    fn error_fields_are_read_in_order_and_only_own_data_is_converted_or_visited() {
        let mut state = SERIALIZE;
        for (fact, action) in [
            (ERROR, READ_NAME),
            (STRING, SET_NAME),
            (UNDEFINED, MESSAGE),
            (DATA, STRINGIFY),
            (UNDEFINED, STACK),
            (UNDEFINED, CAUSE),
            (DATA, SUBGRAPH),
            (UNDEFINED, FINISH),
        ] {
            state = step(state, fact);
            assert_eq!(state, action);
        }
        assert_eq!(step(READ_NAME, OTHER), MESSAGE);
        for descriptor in [ACCESSOR, UNDEFINED] {
            assert_eq!(step(MESSAGE, descriptor), STACK);
            assert_eq!(step(CAUSE, descriptor), FINISH);
        }
        for field in [
            READ_NAME, SET_NAME, MESSAGE, STRINGIFY, STACK, CAUSE, SUBGRAPH,
        ] {
            assert_eq!(step(field, u32::MAX), TYPE_ERROR);
        }
    }
}
