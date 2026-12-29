//! Hash only the ordered pair of SDK trees. Value maps can sort keys, and
//! Dart encodes whole dimensions as 390.0 where the original digest used 390.
use super::*;
use serde::{
    Deserialize, Deserializer,
    de::{MapAccess, SeqAccess, Visitor},
};
#[derive(Deserialize)]
struct Capture {
    tree: Compact,
}
struct Compact(String);
impl<'de> Deserialize<'de> for Compact {
    fn deserialize<D: Deserializer<'de>>(decoder: D) -> std::result::Result<Self, D::Error> {
        decoder.deserialize_any(Ordered)
    }
}
struct Ordered;
impl<'de> Visitor<'de> for Ordered {
    type Value = Compact;
    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("a strut fact tree")
    }
    fn visit_bool<E>(self, n: bool) -> std::result::Result<Compact, E> {
        Ok(Compact(n.to_string()))
    }
    fn visit_unit<E>(self) -> std::result::Result<Compact, E> {
        Ok(Compact("null".into()))
    }
    fn visit_i64<E>(self, n: i64) -> std::result::Result<Compact, E> {
        Ok(Compact(n.to_string()))
    }
    fn visit_u64<E>(self, n: u64) -> std::result::Result<Compact, E> {
        Ok(Compact(n.to_string()))
    }
    fn visit_f64<E>(self, n: f64) -> std::result::Result<Compact, E> {
        Ok(Compact(n.to_string()))
    }
    fn visit_str<E>(self, s: &str) -> std::result::Result<Compact, E> {
        Ok(Compact(json!(s).to_string()))
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> std::result::Result<Compact, A::Error> {
        let mut parts = vec![];
        while let Some(Compact(v)) = a.next_element()? {
            parts.push(v)
        }
        Ok(Compact(format!("[{}]", parts.join(","))))
    }
    fn visit_map<A: MapAccess<'de>>(self, mut m: A) -> std::result::Result<Compact, A::Error> {
        let mut parts = vec![];
        while let Some((key, Compact(v))) = m.next_entry::<String, Compact>()? {
            parts.push(format!("{}:{v}", json!(key)))
        }
        Ok(Compact(format!("{{{}}}", parts.join(","))))
    }
}
pub(super) fn fingerprint(dir: &Path, probe: &str) -> Result<String> {
    let load = |phase: &str| -> Result<String> {
        let bytes = fs::read(dir.join(format!("native/{probe}-{phase}.json")))?;
        let capture: Capture = serde_json::from_slice(&bytes)?;
        Ok(capture.tree.0)
    };
    let pair = format!("[{},{}]", load("before")?, load("given")?);
    Ok(format!("{:x}", Sha256::digest(pair)))
}
#[test]
fn original_tree_digest() -> Result {
    assert_eq!(
        fingerprint(
            &archive("flutter-strut-resets").join("390x844"),
            "paragraph"
        )?,
        "e0059a7a27afcd0349ce1a168b1ae023532449696466f47c7a10a6c77a8a14e4"
    );
    Ok(())
}
