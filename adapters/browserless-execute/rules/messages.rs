//! Worker message boundaries. The ECMAScript engine owns the actual graph,
//! iterator and backing stores. Decide Web IDL overloads and non-native
//! serialization here, before transferring an ArrayBuffer can detach it.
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
        (VALIDATE, BUFFER) => FINISH,
        (VALIDATE, _) => DATA_ERROR,
        // The native serializer cannot see the private data of DOM wrappers.
        // Never fall back to an empty record for a platform object.
        (SERIALIZE, NATIVE) => COPY,
        (SERIALIZE, RECORD) => PROPERTIES,
        (SERIALIZE, ARRAY) => INDEXED,
        (SERIALIZE, MAP) => ENTRIES,
        (SERIALIZE, SET) => VALUES,
        (SERIALIZE, BLOB) => BYTES,
        (SERIALIZE, FILE) => NAMED_BYTES,
        (SERIALIZE, EXCEPTION) => DOM_ERROR,
        (SERIALIZE, _) => DATA_ERROR,
        _ => TYPE_ERROR,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn distinguish_platform_data_from_ordinary_enumerable_properties() {
        for (kind, expected) in [
            (NATIVE, COPY),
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
}
