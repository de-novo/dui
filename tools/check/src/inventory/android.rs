//! Join literal @attr references to exact XML styleables and public JVM
//! members. An association is not a type judgement, proof of equivalence, or
//! support for the input. Keep ambiguous and missing endpoints visible.
use super::{
    Map, Set,
    classification::{self, Role},
    facts::Declaration,
};
use crate::Result;
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{BufRead, BufReader},
    path::Path,
};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Tag {
    file: String,
    line: usize,
    kind: String,
    owner: String,
    name: String,
    parameters: Vec<String>,
    styleable: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Association {
    tag: Tag,
    xml: Set<String>,
    api: Set<String>,
    status: &'static str,
}

#[derive(Default)]
pub struct Resources {
    attributes: Map<String, Set<String>>,
    visual: Set<String>,
    members: Map<String, Vec<(String, Vec<String>)>>,
    pub by_member: Map<String, Set<String>>,
    pub by_attr: Map<String, Set<String>>,
}

fn parameters(signature: &str) -> Option<Vec<String>> {
    let (mut args, _) = signature.strip_prefix('(')?.split_once(')')?;
    let mut result = Vec::new();
    while !args.is_empty() {
        let subject = args.trim_start_matches('[');
        let dimensions = args.len() - subject.len();
        let value = match subject.as_bytes().first()? {
            b'L' => {
                let (class, rest) = subject[1..].split_once(';')?;
                args = rest;
                class.replace(['/', '$'], ".")
            }
            primitive => {
                args = &subject[1..];
                match primitive {
                    b'Z' => "boolean",
                    b'I' => "int",
                    b'F' => "float",
                    b'J' => "long",
                    b'S' => "short",
                    b'D' => "double",
                    b'C' => "char",
                    b'B' => "byte",
                    _ => return None,
                }
                .to_owned()
            }
        };
        result.push(value + &"[]".repeat(dimensions));
    }
    Some(result)
}

impl Resources {
    pub fn insert(&mut self, d: &Declaration) -> Result {
        if d.platform != "Android" {
            return Ok(());
        }
        match d.kind.as_str() {
            "android-attr" | "android-manifest" => {
                let name = d
                    .path
                    .strip_prefix("R.attr.")
                    .ok_or("Missing R.attr name")?;
                for site in d.attributes["declarations"]
                    .as_array()
                    .ok_or("Missing attribute declarations")?
                {
                    if let Some(owner) = site["owner"].as_str() {
                        self.attributes
                            .entry(format!("{owner}_{name}"))
                            .or_default()
                            .insert(d.id.clone());
                    }
                }
                if classification::classify(d, false).role == Role::Style {
                    self.visual.insert(d.id.clone());
                }
            }
            "android-ctor" | "android-method" | "android-type" | "android-field" => {
                let member = d
                    .identity
                    .split_once(':')
                    .map_or(d.identity.as_str(), |v| v.0);
                let args = if matches!(d.kind.as_str(), "android-ctor" | "android-method") {
                    parameters(
                        d.attributes["descriptor"]
                            .as_str()
                            .ok_or("Missing descriptor")?,
                    )
                    .ok_or("Malformed descriptor")?
                } else {
                    vec![]
                };
                let kind = match d.kind.as_str() {
                    "android-type" => "type",
                    "android-field" => "field",
                    _ => "method",
                };
                self.members
                    .entry(format!("{kind}:{member}"))
                    .or_default()
                    .push((d.id.clone(), args));
            }
            _ => (),
        }
        Ok(())
    }

    fn associate(&mut self, tag: Tag) -> Association {
        let endpoint = if tag.kind == "type" {
            tag.owner.clone()
        } else {
            format!("{}#{}", tag.owner, tag.name)
        };
        let mut api = Set::new();
        for (id, params) in self
            .members
            .get(&format!("{}:{endpoint}", tag.kind))
            .into_iter()
            .flatten()
        {
            if params.len() == tag.parameters.len()
                && params.iter().zip(&tag.parameters).all(|(full, source)| {
                    full == source || full.strip_suffix(source).is_some_and(|p| p.ends_with('.'))
                })
            {
                api.insert(id.clone());
            }
        }
        let xml = self
            .attributes
            .get(&tag.styleable)
            .cloned()
            .unwrap_or_default();
        let status = if tag.styleable.is_empty() {
            "unrecognized-tag"
        } else if xml.is_empty() {
            "no-public-xml-site"
        } else if api.is_empty() {
            "no-public-api-site"
        } else if api.len() != 1 || xml.len() != 1 {
            "ambiguous"
        } else if let (Some(id), Some(attr)) = (api.first(), xml.first()) {
            self.by_member
                .entry(id.clone())
                .or_default()
                .insert(attr.clone());
            self.by_attr
                .entry(attr.clone())
                .or_default()
                .insert(id.clone());
            "related"
        } else {
            "ambiguous"
        };
        Association {
            tag,
            xml,
            api,
            status,
        }
    }

    pub fn related(&self, id: &str) -> Option<&Set<String>> {
        self.by_member.get(id).or_else(|| self.by_attr.get(id))
    }

    pub fn roles(&self, d: &Declaration) -> Option<classification::Decision> {
        if d.platform != "Android" || d.kind != "android-method" {
            return None;
        }
        let linked = self.by_member.get(&d.id)?;
        if linked.is_disjoint(&self.visual) {
            return None;
        }
        let name = d.path.rsplit('.').next()?;
        // Android documents the color alongside the selection that activates
        // it. A range of character offsets is not a color declaration.
        if matches!(
            d.path.as_str(),
            "android.widget.TextView.setSearchResultHighlights"
                | "android.widget.TextView.setFocusedSearchResultIndex"
                | "android.widget.TextView.getSearchResultHighlights"
                | "android.widget.TextView.getFocusedSearchResultIndex"
        ) {
            Some(classification::decide(
                Role::Condition,
                "highlight-selection",
            ))
        } else if name.starts_with("set") {
            Some(classification::surface(
                "android-method",
                "xml-related-setter",
            ))
        } else if (name.starts_with("get") || name.starts_with("is"))
            && d.attributes["descriptor"]
                .as_str()
                .is_some_and(|s| s.starts_with("()"))
        {
            Some(classification::decide(Role::Alias, "xml-related-accessor"))
        } else {
            None
        }
    }

    pub fn link(&mut self, root: &Path, out: &Path) -> Result {
        let reader = BufReader::new(File::open(root.join("android-tags.jsonl"))?);
        let mut links = Vec::new();
        for line in reader.lines() {
            let tag: Tag = serde_json::from_str(&line?)?;
            if tag.line == 0
                || !tag.file.starts_with("src/android/")
                || !matches!(tag.kind.as_str(), "method" | "type" | "field")
            {
                return Err("Unexpected Android source reference".into());
            }
            links.push(self.associate(tag));
        }
        if self.by_attr.is_empty() {
            return Err("Missing Android styleable links".into());
        }
        fs::write(
            out.join("android-xml-links.json"),
            serde_json::to_vec(&links)?,
        )?;
        Ok(())
    }
}

#[test]
fn qualified_references_never_resolve_ambiguous_or_erased_parameters() {
    assert_eq!(
        parameters("([[I[Ljava/lang/String;ZLandroid/graphics/Paint$FontMetrics;)V")
            .expect("descriptor"),
        [
            "int[][]",
            "java.lang.String[]",
            "boolean",
            "android.graphics.Paint.FontMetrics"
        ]
    );
    assert!(parameters("(Lmalformed)V").is_none());
    let mut links = Resources::default();
    let tag = || Tag {
        file: "src/android/Example.java".into(),
        line: 20,
        kind: "method".into(),
        owner: "android.Widget".into(),
        name: "setStyle".into(),
        parameters: vec!["Mode".into()],
        styleable: "Widget_style".into(),
    };
    let key = "method:android.Widget#setStyle".to_owned();
    links
        .attributes
        .insert("Widget_style".into(), Set::from(["ref".into()]));
    links.members.insert(
        key.clone(),
        vec![
            ("one".into(), vec!["android.widget.Mode".into()]),
            ("two".into(), vec!["android.widget.OtherMode".into()]),
            ("three".into(), vec!["android.text.Mode".into()]),
        ],
    );
    assert_eq!(links.associate(tag()).status, "ambiguous");
    assert!(links.by_member.is_empty());
    let exact = Tag {
        parameters: vec!["widget.Mode".into()],
        ..tag()
    };
    assert_eq!(links.associate(exact).status, "related");
    assert_eq!(links.by_member["one"], Set::from(["ref".into()]));
    let unknown = Tag {
        parameters: vec!["Mode<T>".into()],
        ..tag()
    };
    assert_eq!(links.associate(unknown).status, "no-public-api-site");
    let absent = Tag {
        styleable: "Widget_other".into(),
        ..tag()
    };
    assert_eq!(links.associate(absent).status, "no-public-xml-site");
}
