//! The binding for the scripts of the measuring hosts. Node keeps the values of a call in a
//! table, and only their JSON or text crosses. No handle or borrowed memory survives a call.
use super::tint;
use dui_native_map::foundation::fact::FactValue as F;

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
struct Js(u32);

#[link(wasm_import_module = "objects")]
unsafe extern "C" {
    fn string(ptr: *const u8, len: usize) -> Js;
    fn length(value: Js) -> usize;
    fn copy_bytes(value: Js, ptr: *mut u8, len: usize);
    fn failure(value: Js);
    fn stringify(value: Js) -> Js;
    fn parse(value: Js) -> Js;
}

// The paired TS imports only index this call's handle table. String transfers
// copy exactly the byte length negotiated synchronously with the host.
impl Js {
    const UNDEFINED: Self = Self(0);
    fn str(text: &str) -> Self {
        unsafe { string(text.as_ptr(), text.len()) }
    }
    fn text(self) -> String {
        let mut buf = vec![0; unsafe { length(self) }];
        unsafe { copy_bytes(self, buf.as_mut_ptr(), buf.len()) };
        String::from_utf8(buf).unwrap_or_default()
    }
}
type Reply = Result<Js, String>;
// Export named functions rather than duplicating an operation-number table in Node.
// The receiver and arguments occupy slots 4 through 10 after the four JS constants.
macro_rules! operation {
    ($name:ident, |$($param:ident),*| $body:expr) => {
        #[unsafe(no_mangle)]
        pub extern "C" fn $name() -> u32 {
            let mut args = (4..).map(Js);
            $(let $param = args.next().expect("unbounded arguments");)*
            finish($body)
        }
    };
}
fn finish(result: Reply) -> u32 {
    match result {
        Ok(v) => v.0,
        Err(reason) => {
            unsafe { failure(Js::str(&reason)) };
            0
        }
    }
}
operation!(changed, |_f, usual, own, noise| input_fact(usual)
    .and_then(|usual| {
        let noise = input_fact(noise)?.number().unwrap_or_default();
        tint::changed(&usual, &input_fact(own)?, noise)
    })
    .and_then(|colors| transfer(&colors)));
fn transfer(value: &F) -> Result<Js, String> {
    let text = serde_json::to_string(value).map_err(|e| e.to_string())?;
    Ok(unsafe { parse(Js::str(&text)) })
}
operation!(mac_reason_for, |_f, one| input_fact(one).map(|one| {
    let field = |name| one.string(name).unwrap_or_default();
    super::selection::reason(field("kind"), field("variant")).map_or(Js::UNDEFINED, Js::str)
}));
fn input_fact(input: Js) -> Result<F, String> {
    serde_json::from_str(&unsafe { stringify(input) }.text()).map_err(|e| e.to_string())
}

#[path = "table_host.rs"]
mod table_host;
