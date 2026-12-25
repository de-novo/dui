//! Class bindings use exact names first, then a package, then a short
//! spelling. Content also accepts a change of package and a constructor's
//! base class. Keep those two precedence orders distinct.
use super::{BTreeMap, F, overlay};
use serde::Serialize;

#[derive(Serialize)]
pub struct Constructor<'a> {
    #[serde(rename = "type")]
    pub class: &'a str,
    pub said: &'a F,
}

pub fn constructors(table: &F) -> BTreeMap<&str, Constructor<'_>> {
    table
        .at("constructors")
        .pairs()
        .iter()
        .filter_map(|(name, said)| {
            let (class, _) = name.rsplit_once('.')?;
            Some((name.as_str(), Constructor { class, said }))
        })
        .collect()
}

type Constructors<'a> = BTreeMap<&'a str, Constructor<'a>>;

#[derive(Serialize)]
pub(super) struct Index {
    look: F,
    environment_inputs: std::collections::BTreeSet<String>,
    tint_inputs: [Vec<String>; 2],
    pub(super) shared: F,
    pub(super) bindings: BTreeMap<String, F>,
    pub(super) aliases: BTreeMap<String, String>,
    pub(super) names: BTreeMap<String, Vec<String>>,
    pub(super) common: BTreeMap<String, F>,
}

fn packages(prefixes: &F) -> impl Iterator<Item = &str> {
    prefixes.items().iter().filter_map(F::text)
}

pub fn candidates(prefixes: &F, name: &str) -> Vec<String> {
    let mut names = vec![name.to_owned()];
    names.extend(packages(prefixes).filter_map(|p| name.strip_prefix(p).map(String::from)));
    for i in 0..names.len() {
        let bare = names[i].clone();
        names.extend(packages(prefixes).map(|p| format!("{p}{bare}")));
    }
    names
}

fn class_names(prefixes: &F, name: &str, constructors: &Constructors) -> Vec<String> {
    let mut names = candidates(prefixes, name);
    let mut class = name;
    while let Some(made) = constructors.get(class) {
        class = made.class;
        names.extend(candidates(prefixes, class));
    }
    names
}

fn bindings(table: &F, made: &Constructors) -> BTreeMap<String, F> {
    let mut result = BTreeMap::new();
    let classes = table.at("classes");
    for (name, rule) in classes.pairs() {
        let like = rule.string("like").map_or(&F::Null, |key| classes.at(key));
        let mut local = rule.clone();
        local.assign("like", None);
        let base = F::object([("look", table.at("look").clone())]);
        result.insert(name.clone(), overlay(&overlay(&base, like), &local));
    }
    for (&name, constructor) in made {
        if !classes.has(name)
            && let Some(class) = result.get(constructor.class)
        {
            result.insert(name.into(), overlay(class, constructor.said));
        }
    }
    result
}

fn aliases(table: &F, bindings: &BTreeMap<String, F>) -> BTreeMap<String, String> {
    let mut names: BTreeMap<_, _> = bindings.keys().map(|k| (k.clone(), k.clone())).collect();
    for prefix in packages(table.at("prefixes")) {
        for (key, _) in table.at("classes").pairs() {
            if let Some(bare) = key.strip_prefix(prefix) {
                names.entry(bare.into()).or_insert_with(|| key.clone());
            }
        }
    }
    for prefix in packages(table.at("prefixes")) {
        for (key, _) in table.at("classes").pairs() {
            names
                .entry(format!("{prefix}{key}"))
                .or_insert_with(|| key.clone());
        }
    }
    names
}

impl Index {
    pub(super) fn new(content: &F, all: &F, platform: &str) -> Self {
        let table = all.at(platform);
        let parent = table
            .string("extends")
            .map_or(&F::Null, |name| all.at(name));
        let shared = table.field("arguments").unwrap_or(parent.at("arguments"));
        let made = constructors(table);
        let bindings = bindings(table, &made);
        let aliases = aliases(table, &bindings);
        let mut names = BTreeMap::new();
        let prefixes = content.at("prefixes");
        let mut add = |name: &str| {
            names
                .entry(name.to_owned())
                .or_insert_with(|| class_names(prefixes, name, &made));
        };
        for key in bindings
            .keys()
            .chain(content.at("types").pairs().iter().map(|(k, _)| k))
        {
            add(key);
            for p in packages(prefixes) {
                if let Some(short) = key.strip_prefix(p) {
                    add(short)
                }
            }
        }
        let any = content.at("types").at("*");
        let mut common = BTreeMap::from([("*".into(), overlay(any, &F::Null))]);
        for (kind, v) in content.at("kinds").pairs() {
            common.insert(kind.clone(), overlay(any, v));
        }
        // The transport can skip an empty environment if none of the
        // arguments could supply one, without inspecting SDK values.
        let env = content.at("environment");
        let environment_inputs = env
            .at("holders")
            .pairs()
            .iter()
            .chain(
                env.at("passes")
                    .pairs()
                    .iter()
                    .flat_map(|(_, paths)| paths.pairs()),
            )
            .filter_map(|(path, _)| path.split('.').next().map(str::to_owned))
            .collect();
        Self {
            environment_inputs,
            tint_inputs: super::widgets::theme::tint::inputs(platform),
            look: table.at("look").clone(),
            shared: overlay(shared, &F::Null),
            bindings,
            aliases,
            names,
            common,
        }
    }
}
