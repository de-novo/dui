//! Android View attributes and Compose modifiers. Selection uses only
//! observed inputs. The host retains SDK callbacks and declaration sources.
use super::*;
mod compose;
mod defaults;
mod gravity;
mod parents;
mod parts;
#[cfg(test)]
mod tests;
mod views;
pub(super) use views::view;

macro_rules! views {
 ($($variant:ident),+ $(,)?)=>{
 #[derive(Clone,Copy,Deserialize,Serialize,PartialEq,Eq)]
 #[serde(rename_all="camelCase")]
 pub enum View{$($variant),+}
 pub(super) const VIEWS:&[View]=&[$(View::$variant),+];
 }
}
views! {ViewGravity,LayoutGravity,Orientation,BaselineAligned,Divider,ShowDividers,DividerPadding,BackgroundTint,RaisedBy,SingleLine,Ems,InputType,AnyFlag,OwnedSize,ParentEdge,SpanFrom,FillViewport,GridViewTracks,GridViewWidth,ContentTracks}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Append,
    Compose,
    Part(parts::Kind),
    Parent(parents::Kind),
    Default(defaults::Kind),
}
impl Action {
    pub(super) fn read(self, v: &F) -> Option<F> {
        match self {
            Self::Append => compose::append(v),
            Self::Compose => compose::arrange(v),
            Self::Part(k) => parts::read(k, v),
            Self::Parent(k) => parents::read(k, v),
            Self::Default(k) => defaults::read(k, v),
        }
    }
}
fn pos(i: usize) -> Option<F> {
    Some(n(f64::from(u32::try_from(i).ok()?)))
}
fn words(s: &str) -> impl Iterator<Item = &str> {
    s.split('|').map(|part| {
        part.trim_matches(|c: char| (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}')
    })
}
fn simple(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or_default()
}
fn present<'a>(v: &'a F, k: &str) -> Option<&'a F> {
    v.field(k).filter(|x| **x != F::Null)
}
fn error(reason: &str) -> F {
    obj([("error", text(reason))])
}
fn truthy(v: &F) -> bool {
    match v {
        F::Null => false,
        F::Bool(x) => *x,
        F::Number(x) => x.value != 0.,
        F::Text(s) => !s.is_empty(),
        F::List(_) | F::Record(_) => true,
    }
}
