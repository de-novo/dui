//! The client entry APIs of each UI library, read from `stacks.toml`.

use std::sync::OnceLock;

const STACKS_TOML: &str = include_str!("../../../../stacks.toml");

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct BootstrapSpec {
    pub module: String,
    pub mount_methods_min1: Vec<String>,
    pub mount_methods_min2: Vec<String>,
    pub root_factory_methods: Vec<String>,
    pub element_arg0_methods: Vec<String>,
    pub element_arg1_methods: Vec<String>,
    pub ambient_globals: Vec<String>,
}

impl BootstrapSpec {
    pub(super) fn from_module(module: &str) -> Option<&'static Self> {
        specs().iter().find(|entry| entry.module == module)
    }

    pub(super) fn from_ambient_global(name: &str) -> Option<&'static Self> {
        specs()
            .iter()
            .find(|entry| entry.ambient_globals.iter().any(|global| global == name))
    }

    pub(super) fn min_mount_args(&self, method: &str) -> Option<usize> {
        if self.mount_methods_min1.iter().any(|item| item == method) {
            Some(1)
        } else if self.mount_methods_min2.iter().any(|item| item == method) {
            Some(2)
        } else {
            None
        }
    }

    pub(super) fn is_root_factory(&self, method: &str) -> bool {
        self.root_factory_methods.iter().any(|item| item == method)
    }

    pub(super) fn element_arg_index(&self, method: &str) -> Option<usize> {
        if self.element_arg0_methods.iter().any(|item| item == method) {
            Some(0)
        } else if self.element_arg1_methods.iter().any(|item| item == method) {
            Some(1)
        } else {
            None
        }
    }
}

fn strip_toml_comment(raw: &str) -> &str {
    let mut in_quotes = false;
    let mut escaped = false;
    for (idx, ch) in raw.char_indices() {
        if in_quotes {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_quotes = false;
            }
        } else if ch == '"' {
            in_quotes = true;
        } else if ch == '#' {
            return raw[..idx].trim();
        }
    }
    raw.trim()
}

fn unquote_toml_string(raw: &str) -> Option<String> {
    let inner = raw.trim().strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next()? {
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                'n' => out.push('\n'),
                't' => out.push('\t'),
                'r' => out.push('\r'),
                other => out.push(other),
            }
        } else {
            out.push(ch);
        }
    }
    Some(out)
}

fn parse_toml_string_array(raw: &str) -> Option<Vec<String>> {
    let inner = raw.trim().strip_prefix('[')?.strip_suffix(']')?.trim();
    if inner.is_empty() {
        return Some(Vec::new());
    }
    let mut out = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut escaped = false;
    for ch in inner.chars() {
        if in_quotes {
            current.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_quotes = false;
            }
        } else if ch == '"' {
            in_quotes = true;
            current.push(ch);
        } else if ch == ',' {
            if !current.trim().is_empty() {
                out.push(unquote_toml_string(&current)?);
            }
            current.clear();
        } else {
            current.push(ch);
        }
    }
    if !current.trim().is_empty() {
        out.push(unquote_toml_string(&current)?);
    }
    Some(out)
}

fn parse_bootstrap_specs(text: &str) -> Vec<BootstrapSpec> {
    let mut out = Vec::new();
    let mut active: Option<BootstrapSpec> = None;

    for raw_line in text.lines() {
        let line = strip_toml_comment(raw_line);
        if line.is_empty() {
            continue;
        }
        if line == "[stack.bootstrap]" {
            if let Some(spec) = active.take()
                && !spec.module.is_empty()
            {
                out.push(spec);
            }
            active = Some(BootstrapSpec::default());
            continue;
        }
        if line.starts_with('[') {
            if let Some(spec) = active.take()
                && !spec.module.is_empty()
            {
                out.push(spec);
            }
            continue;
        }
        let Some(spec) = active.as_mut() else {
            continue;
        };
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key.trim() {
            "module" => {
                if let Some(module) = unquote_toml_string(value) {
                    spec.module = module;
                }
            }
            "mount_methods_min1" => {
                if let Some(items) = parse_toml_string_array(value) {
                    spec.mount_methods_min1 = items;
                }
            }
            "mount_methods_min2" => {
                if let Some(items) = parse_toml_string_array(value) {
                    spec.mount_methods_min2 = items;
                }
            }
            "root_factory_methods" => {
                if let Some(items) = parse_toml_string_array(value) {
                    spec.root_factory_methods = items;
                }
            }
            "element_arg0_methods" => {
                if let Some(items) = parse_toml_string_array(value) {
                    spec.element_arg0_methods = items;
                }
            }
            "element_arg1_methods" => {
                if let Some(items) = parse_toml_string_array(value) {
                    spec.element_arg1_methods = items;
                }
            }
            "ambient_globals" => {
                if let Some(items) = parse_toml_string_array(value) {
                    spec.ambient_globals = items;
                }
            }
            _ => {}
        }
    }
    if let Some(spec) = active
        && !spec.module.is_empty()
    {
        out.push(spec);
    }
    out
}

pub fn specs() -> &'static [BootstrapSpec] {
    static SPECS: OnceLock<Vec<BootstrapSpec>> = OnceLock::new();
    SPECS
        .get_or_init(|| parse_bootstrap_specs(STACKS_TOML))
        .as_slice()
}
