// The generator writes these codes beside the Wasm. The host never has
// to duplicate the discriminants or guess the representation of a state.
macro_rules! protocol {
    ($($name:ident = $value:literal),+ $(,)?) => {
        $(const $name: u32 = $value;)+
        pub const CODES: &[(&str, u32)] = &[$((stringify!($name), $name)),+];
    }
}
pub(crate) use protocol;
