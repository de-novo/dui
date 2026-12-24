//! A select and the text of its selected item.

use super::{
    component_id, expand, expanded_tags, expanded_text, extract_model, fixture_with_packages,
    slot_id,
};
use dui_expand::{ExpandOptions, InputValues, expand_model};
use serde_json::Value;

#[test]
fn select_wrapper_forwards_open_independently_of_selected_value() {
    let source = r#"
import { Select as Picker } from 'radix-ui';
import { Panel } from 'unknown-package';
function Field({...props}: any) { return <Picker.Root {...props} />; }
function Options({...props}: any) {
  return <Picker.Portal><Picker.Content {...props} /></Picker.Portal>;
}
export function Example({open}: any) {
  return <Panel>
    <Field value="a" defaultOpen open={open}>
      <Picker.Trigger>Choose item</Picker.Trigger>
      <Options><Picker.Item value="a">First option</Picker.Item></Options>
    </Field>
    <Picker.Root>
      <Picker.Portal>
        <span>Portal sibling</span>
        <Picker.Content forceMount>Explicitly mounted</Picker.Content>
      </Picker.Portal>
    </Picker.Root>
    <span>Sibling</span>
  </Panel>;
}
"#;
    let dir = fixture_with_packages(&[("radix-ui", "1.8.1")], source);
    let model = extract_model(dir.path());
    for open in [None, Some(false), Some(true)] {
        let mut values = InputValues::default();
        if let Some(value) = open {
            values
                .slots
                .insert(slot_id(&model, "Example", "open"), Value::Bool(value));
        }
        let expanded = expand(&model, "Example", values);
        let text = expanded_text(&expanded);
        assert!(text.contains("Choose item") && text.contains("Sibling"));
        assert!(text.contains("Portal sibling") && text.contains("Explicitly mounted"));
        assert_eq!(text.contains("First option"), open == Some(true));
        if open.is_none() {
            assert!(expanded.report.placeholders > 0);
        }
    }
    for version in [None, Some("1.8.0"), Some("2.0.0")] {
        let packages: Vec<_> = version.into_iter().map(|v| ("radix-ui", v)).collect();
        let dir = fixture_with_packages(&packages, source);
        let model = extract_model(dir.path());
        let expanded = expand(&model, "Example", InputValues::default());
        assert!(expanded_text(&expanded).contains("First option"));
    }
}

#[test]
fn selection_projects_only_the_matching_item_text_into_an_empty_display() {
    let source = r#"
import { Select as Pick } from 'radix-ui';
function Options() {
  return <Pick.Portal><Pick.Content>
    <Pick.Item value="x">Ornament<Pick.ItemText>Chosen label</Pick.ItemText></Pick.Item>
    <Pick.Item value="y"><Pick.ItemText>Other label</Pick.ItemText></Pick.Item>
  </Pick.Content></Pick.Portal>;
}
export function Example({choice}: any) {
  return <Pick.Root value={choice} defaultValue="y">
    <Pick.Trigger><Pick.Value placeholder="Choose one" /></Pick.Trigger>
    <Options />
  </Pick.Root>;
}
export function Custom() {
  return <Pick.Root defaultValue="x"><Pick.Value>Custom label</Pick.Value><Options /></Pick.Root>;
}
"#;
    let dir = fixture_with_packages(&[("radix-ui", "1.8.1")], source);
    let model = extract_model(dir.path());
    for (choice, expected) in [
        (Some("x"), Some("Chosen label")),
        (Some(""), Some("Choose one")),
        (None, None),
        (Some("missing"), None),
    ] {
        let mut inputs = InputValues::default();
        if let Some(choice) = choice {
            inputs
                .slots
                .insert(slot_id(&model, "Example", "choice"), choice.into());
        }
        let expanded = expand(&model, "Example", inputs);
        let text = expanded_text(&expanded);
        assert!(!text.contains("Ornament") && !text.contains("Other label"));
        assert!(!expanded_tags(&expanded).contains(&"Select.Content".to_owned()));
        if let Some(label) = expected {
            assert!(
                text.contains(&format!(
                    r#""parts":[{{"kind":"literal","value":"{label}"}}"#
                )),
                "{text}"
            );
        } else {
            assert!(text.contains("unresolved selected label"));
        }
    }
    let mut values = InputValues::default();
    values
        .slots
        .insert(slot_id(&model, "Example", "choice"), "x".into());
    let settled = expand_model(
        &model,
        &ExpandOptions {
            component: component_id(&model, "Example"),
            values,
            viewport: None,
            root_font_size: None,
            settled_execution: true,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("settled execution keeps its own display");
    assert!(!expanded_text(&settled).contains("Chosen label"));
    let custom = expanded_text(&expand(&model, "Custom", InputValues::default()));
    assert!(custom.contains("Custom label") && !custom.contains("Chosen label"));
}

#[test]
fn selection_rejects_partial_or_ambiguous_labels_and_scopes_nested_roots() {
    let source = r#"
import { Select as S } from 'radix-ui';
export function Partial({suffix}: any) {
  return <S.Root defaultValue="x"><S.Value/><S.Content>
    <S.Item value="x"><S.ItemText>Prefix {suffix}</S.ItemText></S.Item>
  </S.Content></S.Root>;
}
export function Ambiguous({other}: any) {
  return <S.Root defaultValue="x"><S.Value/><S.Content>
    <S.Item value="x"><S.ItemText>First</S.ItemText></S.Item>
    <S.Item value={other}><S.ItemText>Second</S.ItemText></S.Item>
  </S.Content></S.Root>;
}
export function Duplicate() {
  return <S.Root defaultValue="x"><S.Value/><S.Content>
    <S.Item value="x"><S.ItemText>First</S.ItemText></S.Item>
    <S.Item value="x"><S.ItemText>Second</S.ItemText></S.Item>
  </S.Content></S.Root>;
}
export function Nested() {
  return <S.Root defaultValue="x"><S.Value/><S.Content>
    <S.Root defaultValue="x"><S.Value/><S.Content>
      <S.Item value="x"><S.ItemText>Inner label</S.ItemText></S.Item>
    </S.Content></S.Root>
    <S.Item value="x"><S.ItemText>Outer label</S.ItemText></S.Item>
  </S.Content></S.Root>;
}
"#;
    let dir = fixture_with_packages(&[("radix-ui", "1.8.1")], source);
    let model = extract_model(dir.path());
    for name in ["Partial", "Duplicate", "Ambiguous"] {
        let text = expanded_text(&expand(&model, name, InputValues::default()));
        assert!(text.contains("unresolved selected label"));
        assert!(!text.contains("Prefix") && !text.contains("First") && !text.contains("Second"));
    }
    let nested = expanded_text(&expand(&model, "Nested", InputValues::default()));
    assert!(nested.contains("Outer label") && !nested.contains("Inner label"));
}
