//! Web IDL sequence conversion for URLSearchParams. One stateless step
//! requests one operation on a live JS value. The caller owns both iterators
//! so a getter can recursively construct another instance without interference.
//! https://webidl.spec.whatwg.org/#create-sequence-from-iterable
//! https://url.spec.whatwg.org/#urlsearchparams-initialize

// The generator writes these codes beside the Wasm. The host never has
// to duplicate the discriminants or guess the representation of a state.
macro_rules! protocol {
    ($($name:ident = $value:literal),+ $(,)?) => {
        $(const $name: u32 = $value;)+
        pub const CODES: &[(&str, u32)] = &[$((stringify!($name), $name)),+];
    }
}

protocol! {
    INPUT = 0, METHOD = 1, OPEN = 2, NEXT_METHOD = 3, NEXT = 4,
    DONE = 5, VALUE = 6, STRING = 7, FINISH_ENTRY = 8,
    USE_INPUT = 9, USE_RECORD = 10, USE_PAIRS = 11, TYPE_ERROR = 12,
    RECORD_KEYS = 13, NEXT_KEY = 14, ENUMERABLE = 15, RECORD_PAIR = 16,
    ACTION = 31, INNER = 32, MALFORMED = 64,
    ABSENT = 0, OBJECT = 1, CALLABLE = 2, TRUE = 3, SYMBOL = 4, UNDEFINED = 5, OTHER = 6,
}

pub fn step(state: u32, fact: u32, length: u32) -> u32 {
    if state & !(ACTION | INNER | MALFORMED) != 0 || fact > OTHER {
        return TYPE_ERROR;
    }
    let inner = state & INNER != 0;
    let malformed = state & MALFORMED;
    let level = state & (INNER | MALFORMED);
    let object = matches!(fact, OBJECT | CALLABLE);
    match state & ACTION {
        INPUT if fact == UNDEFINED => USE_PAIRS,
        INPUT if fact == SYMBOL => TYPE_ERROR,
        INPUT if !object => USE_INPUT,
        INPUT => METHOD,
        METHOD if !inner && matches!(fact, ABSENT | UNDEFINED) => RECORD_KEYS,
        // Records visit own keys in the precise order supplied by the object.
        // Skip deleted or non-enumerable keys before any value access.
        RECORD_KEYS | RECORD_PAIR => NEXT_KEY,
        NEXT_KEY if fact == UNDEFINED => USE_RECORD,
        NEXT_KEY => ENUMERABLE,
        ENUMERABLE if fact == TRUE => RECORD_PAIR,
        ENUMERABLE => NEXT_KEY,
        METHOD if fact == CALLABLE => level | OPEN,
        OPEN if object => level | NEXT_METHOD,
        NEXT_METHOD if fact == CALLABLE => level | NEXT,
        NEXT if object => level | DONE,
        DONE if fact != TRUE => level | VALUE,
        DONE if inner => level | FINISH_ENTRY,
        DONE if malformed == 0 => USE_PAIRS,
        VALUE if inner => level | STRING,
        VALUE if object => malformed | INNER | METHOD,
        STRING => level | NEXT,
        // Convert the entire argument before checking tuple lengths. A later
        // conversion exception takes precedence over a malformed earlier pair.
        FINISH_ENTRY => malformed | NEXT | if length == 2 { 0 } else { MALFORMED },
        _ => TYPE_ERROR,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_transfers_cannot_select_a_successful_result() {
        assert_eq!(step(INPUT, OTHER + 1, 0), TYPE_ERROR);
        assert_eq!(step(1 << 7, ABSENT, 0), TYPE_ERROR);
        assert_eq!(step(ACTION, TRUE, 0), TYPE_ERROR);
        assert_eq!(step(USE_PAIRS, ABSENT, 0), TYPE_ERROR);
    }

    #[test]
    fn missing_methods_select_records_only_for_the_outer_union() {
        assert_eq!(step(INPUT, ABSENT, 0), USE_INPUT);
        assert_eq!(step(INPUT, SYMBOL, 0), TYPE_ERROR);
        assert_eq!(step(INPUT, OBJECT, 0), METHOD);
        assert_eq!(step(INPUT, UNDEFINED, 0), USE_PAIRS);
        assert_eq!(step(METHOD, ABSENT, 0), RECORD_KEYS);
        assert_eq!(step(METHOD, UNDEFINED, 0), RECORD_KEYS);
        assert_eq!(step(INNER | METHOD, ABSENT, 0), TYPE_ERROR);
        assert_eq!(step(METHOD, OBJECT, 0), TYPE_ERROR);
        for level in [0, INNER] {
            assert_eq!(step(level | OPEN, ABSENT, 0), TYPE_ERROR);
            assert_eq!(step(level | NEXT_METHOD, OBJECT, 0), TYPE_ERROR);
            assert_eq!(step(level | NEXT, TRUE, 0), TYPE_ERROR);
            assert_eq!(step(level | NEXT, CALLABLE, 0), level | DONE);
        }
    }

    #[test]
    fn only_enumerable_record_keys_are_converted() {
        assert_eq!(step(RECORD_KEYS, OBJECT, 0), NEXT_KEY);
        for key in [SYMBOL, OTHER] {
            assert_eq!(step(NEXT_KEY, key, 0), ENUMERABLE);
        }
        assert_eq!(step(ENUMERABLE, UNDEFINED, 0), NEXT_KEY);
        assert_eq!(step(ENUMERABLE, OTHER, 0), NEXT_KEY);
        assert_eq!(step(ENUMERABLE, TRUE, 0), RECORD_PAIR);
        assert_eq!(step(RECORD_PAIR, ABSENT, 0), NEXT_KEY);
        assert_eq!(step(NEXT_KEY, UNDEFINED, 0), USE_RECORD);
    }

    #[test]
    fn finish_all_conversions_even_after_an_invalid_tuple() {
        for length in [0, 1, 2, 3, u32::MAX] {
            let state = step(INNER | FINISH_ENTRY, ABSENT, length);
            let state = step(state, OBJECT, 0);
            assert_eq!(state & ACTION, DONE);
            let state = step(state, ABSENT, 0);
            let state = step(state, OBJECT, 0);
            assert_eq!(state & (ACTION | INNER), INNER | METHOD);
            let state = step(state, CALLABLE, 0);
            let state = step(state, OBJECT, 0);
            let state = step(state, CALLABLE, 0);
            let state = step(state, OBJECT, 0);
            let state = step(state, TRUE, 0);
            let state = step(state, ABSENT, 2);
            let state = step(state, OBJECT, 0);
            assert_eq!(
                step(state, TRUE, 0),
                if length == 2 { USE_PAIRS } else { TYPE_ERROR }
            );
        }
    }
}
