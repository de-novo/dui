//! Values that cross between JavaScript and the DOM.

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Undefined,
    Null,
    Bool(bool),
    Number(f64),
    Text(String),
    /// A handle of an object of this DOM.
    Object(u32),
    /// A JavaScript value that the host keeps.
    Held(u32),
}

pub type Callback = u32;
pub type Answer = Result<Value, String>;

/// What the DOM needs from the JavaScript side. No DOM state may be borrowed during `call`:
/// the page can come back in.
pub trait Host {
    /// True if the function returned `false`.
    fn call(&self, function: Callback, this: Option<u32>, arguments: &[Value]) -> bool;
    fn property(&self, object: u32, name: &str) -> Answer;
    fn copy(&self, value: u32) -> u32;
    fn stack(&self) -> String;
    /// A text file of the build at an absolute path. None if the build has no such file.
    fn file(&self, path: &str) -> Option<String>;
}

impl Value {
    /// The string conversion of the values that the screen passes as text.
    pub fn text(&self) -> Result<String, String> {
        match self {
            Self::Text(text) => Ok(text.clone()),
            Self::Bool(value) => Ok(value.to_string()),
            // Whole numbers have the same text in both languages.
            Self::Number(value) if value.fract() == 0.0 && value.abs() < 1e15 => {
                Ok(format!("{}", *value as i64))
            }
            Self::Undefined | Self::Null | Self::Number(_) | Self::Object(_) | Self::Held(_) => {
                Err(format!("converting {self:?} to text is not built"))
            }
        }
    }
    pub fn truthy(&self) -> bool {
        match self {
            Self::Undefined | Self::Null => false,
            Self::Bool(value) => *value,
            Self::Number(value) => *value != 0.0 && !value.is_nan(),
            Self::Text(text) => !text.is_empty(),
            Self::Object(_) | Self::Held(_) => true,
        }
    }
}
