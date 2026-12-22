use dui_core::source_model as sm;
use dui_expand::{ExpandOptions, ExpandedModel, InputValues, expand_model};
use dui_lang_typescript::extract;
use serde_json::Value;
use std::{fs, path::Path};

fn fixture_with_packages(packages: &[(&str, &str)], source: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("temporary fixture");
    for (name, version) in packages {
        let package = dir.path().join("node_modules").join(name);
        fs::create_dir_all(&package).expect("package directory");
        fs::write(
            package.join("package.json"),
            format!(r#"{{"name":"{name}","version":"{version}"}}"#),
        )
        .expect("package manifest");
    }
    fs::write(dir.path().join("App.tsx"), source).expect("entry");
    dir
}

fn extract_model(dir: &Path) -> sm::SourceModel {
    let model = extract(dir, Path::new("App.tsx")).expect("extract");
    sm::validate(&model).expect("valid source model");
    model
}

fn component_id(model: &sm::SourceModel, name: &str) -> String {
    model
        .components
        .iter()
        .find(|component| component.name == name)
        .unwrap_or_else(|| panic!("component {name}"))
        .id
        .clone()
}

fn expand(model: &sm::SourceModel, name: &str, values: InputValues) -> ExpandedModel {
    expand_model(
        model,
        &ExpandOptions {
            component: component_id(model, name),
            values,
            viewport: None,
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("expand")
}

fn expanded_text(expanded: &ExpandedModel) -> String {
    serde_json::to_string(&expanded.model).expect("expanded json")
}

fn expanded_tags(expanded: &ExpandedModel) -> Vec<String> {
    fn visit(value: &Value, tags: &mut Vec<String>) {
        if let Some(fields) = value.as_object() {
            if let Some(Value::String(tag)) = fields.get("tag") {
                tags.push(tag.clone());
            }
            for child in fields.values() {
                visit(child, tags);
            }
        } else if let Some(items) = value.as_array() {
            for item in items {
                visit(item, tags);
            }
        }
    }
    let mut tags = Vec::new();
    visit(
        &serde_json::to_value(&expanded.model).expect("expanded json"),
        &mut tags,
    );
    tags
}

fn slot_id(model: &sm::SourceModel, component: &str, name: &str) -> String {
    model
        .components
        .iter()
        .find(|candidate| candidate.name == component)
        .and_then(|component| {
            component
                .slots
                .iter()
                .find(|slot| slot.name == name)
                .map(|slot| slot.id.clone())
        })
        .unwrap_or_else(|| panic!("slot {component}.{name}"))
}

#[test]
fn dialog_direct_alias_and_renamed_exports_match_the_same_rule() {
    let source = r#"
import {useState} from 'react';
import {
  Dialog,
  DialogPortal,
  DialogOverlay,
  DialogContent,
  Dialog as RenamedDialog,
  DialogOverlay as RenamedOverlay,
  DialogContent as RenamedContent,
} from '@radix-ui/react-dialog';

export function DirectAliases() {
  const [open, setOpen] = useState(false);
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <button>Trigger</button>
      <DialogPortal>
        <DialogOverlay />
        <DialogContent><p>Alias copy</p></DialogContent>
      </DialogPortal>
    </Dialog>
  );
}

export function RenamedAliases() {
  return (
    <RenamedDialog defaultOpen modal={false}>
      <RenamedOverlay />
      <RenamedContent><p>Renamed copy</p></RenamedContent>
    </RenamedDialog>
  );
}
"#;
    let dir = fixture_with_packages(&[("@radix-ui/react-dialog", "1.1.15")], source);
    let model = extract_model(dir.path());

    let closed = expand(&model, "DirectAliases", InputValues::default());
    assert!(expanded_text(&closed).contains("Trigger"));
    assert!(!expanded_text(&closed).contains("Alias copy"));
    assert!(
        !expanded_tags(&closed)
            .iter()
            .any(|tag| tag == "DialogOverlay")
    );

    let mut values = InputValues::default();
    values
        .slots
        .insert(slot_id(&model, "DirectAliases", "open"), Value::Bool(true));
    let open = expand(&model, "DirectAliases", values);
    assert!(expanded_text(&open).contains("Alias copy"));
    assert!(
        expanded_tags(&open)
            .iter()
            .any(|tag| tag == "DialogOverlay")
    );
    assert!(!expanded_tags(&open).iter().any(|tag| tag == "Dialog"));

    let renamed = expand(&model, "RenamedAliases", InputValues::default());
    assert!(expanded_text(&renamed).contains("Renamed copy"));
    assert!(
        !expanded_tags(&renamed)
            .iter()
            .any(|tag| tag == "RenamedOverlay"),
        "modal=false omits the aliased DialogOverlay"
    );
}

#[test]
fn alert_dialog_gates_overlay_and_content_without_non_modal_omission() {
    let source = r#"
import {useState} from 'react';
import * as AlertDialogPrimitive from '@radix-ui/react-alert-dialog';
import {
  AlertDialog,
  AlertDialogPortal,
  AlertDialogOverlay,
  AlertDialogContent,
} from '@radix-ui/react-alert-dialog';

export function Closed() {
  const [open, setOpen] = useState(false);
  return (
    <AlertDialogPrimitive.Root open={open} onOpenChange={setOpen}>
      <AlertDialogPrimitive.Trigger>Delete</AlertDialogPrimitive.Trigger>
      <AlertDialogPrimitive.Portal>
        <AlertDialogPrimitive.Overlay />
        <AlertDialogPrimitive.Content><p>Alert copy</p></AlertDialogPrimitive.Content>
      </AlertDialogPrimitive.Portal>
    </AlertDialogPrimitive.Root>
  );
}

export function Uncontrolled() {
  return (
    <AlertDialog>
      <AlertDialogPortal>
        <AlertDialogOverlay />
        <AlertDialogContent><p>Default closed</p></AlertDialogContent>
      </AlertDialogPortal>
    </AlertDialog>
  );
}

export function InitiallyOpen() {
  return (
    <AlertDialog defaultOpen modal={false}>
      <AlertDialogPortal>
        <AlertDialogOverlay />
        <AlertDialogContent><p>Always modal alert</p></AlertDialogContent>
      </AlertDialogPortal>
    </AlertDialog>
  );
}

export function Unknown({open}: any) {
  return (
    <AlertDialog open={open}>
      <AlertDialogContent><p>Unknown alert</p></AlertDialogContent>
    </AlertDialog>
  );
}

export function PortalForced() {
  return (
    <AlertDialog open={false}>
      <AlertDialogPortal forceMount>
        <AlertDialogOverlay />
        <AlertDialogContent><p>Forced alert</p></AlertDialogContent>
      </AlertDialogPortal>
    </AlertDialog>
  );
}
"#;
    let dir = fixture_with_packages(&[("@radix-ui/react-alert-dialog", "1.1.15")], source);
    let model = extract_model(dir.path());

    let closed = expand(&model, "Closed", InputValues::default());
    assert!(expanded_text(&closed).contains("Delete"));
    assert!(!expanded_text(&closed).contains("Alert copy"));
    assert!(!expanded_tags(&closed).iter().any(|tag| tag == "Overlay"));

    let mut values = InputValues::default();
    values
        .slots
        .insert(slot_id(&model, "Closed", "open"), Value::Bool(true));
    let open = expand(&model, "Closed", values);
    assert!(expanded_text(&open).contains("Alert copy"));
    assert!(expanded_tags(&open).iter().any(|tag| tag == "Overlay"));

    let uncontrolled = expand(&model, "Uncontrolled", InputValues::default());
    assert!(!expanded_text(&uncontrolled).contains("Default closed"));

    let initially_open = expand(&model, "InitiallyOpen", InputValues::default());
    assert!(expanded_text(&initially_open).contains("Always modal alert"));
    assert!(
        expanded_tags(&initially_open)
            .iter()
            .any(|tag| tag == "AlertDialogOverlay"),
        "AlertDialog is always modal and must not omit Overlay"
    );

    let unknown = expand(&model, "Unknown", InputValues::default());
    assert!(unknown.report.placeholders > 0);
    assert!(!expanded_text(&unknown).contains("Unknown alert"));

    let forced = expand(&model, "PortalForced", InputValues::default());
    assert!(expanded_text(&forced).contains("Forced alert"));
    assert!(
        expanded_tags(&forced)
            .iter()
            .any(|tag| tag == "AlertDialogOverlay")
    );

    for unverified in [None, Some("0.9.0"), Some("2.0.0")] {
        let pkgs: Vec<(&str, &str)> = unverified
            .into_iter()
            .map(|v| ("@radix-ui/react-alert-dialog", v))
            .collect();
        let dir = fixture_with_packages(&pkgs, source);
        let model = extract_model(dir.path());
        let closed = expand(&model, "Closed", InputValues::default());
        assert!(
            expanded_text(&closed).contains("Alert copy"),
            "version {unverified:?} must remain unverified external elements"
        );
    }
}

#[test]
fn boolean_popup_families_gate_content_on_open_state() {
    struct Family {
        package: &'static str,
        valid_version: &'static str,
        excluded_versions: &'static [Option<&'static str>],
        alias_prefix: &'static str,
        has_sub: bool,
    }
    let families = [
        Family {
            package: "@radix-ui/react-select",
            valid_version: "2.4.1",
            excluded_versions: &[None, Some("2.4.0"), Some("3.0.0")],
            alias_prefix: "Select",
            has_sub: false,
        },
        Family {
            package: "@radix-ui/react-dropdown-menu",
            valid_version: "2.1.16",
            excluded_versions: &[None, Some("0.9.0"), Some("1.9.0"), Some("3.0.0")],
            alias_prefix: "DropdownMenu",
            has_sub: true,
        },
        Family {
            package: "@radix-ui/react-popover",
            valid_version: "1.1.15",
            excluded_versions: &[None, Some("0.9.0"), Some("2.0.0")],
            alias_prefix: "Popover",
            has_sub: false,
        },
        Family {
            package: "@radix-ui/react-tooltip",
            valid_version: "1.2.8",
            excluded_versions: &[None, Some("0.9.0"), Some("2.0.0")],
            alias_prefix: "Tooltip",
            has_sub: false,
        },
        Family {
            package: "@radix-ui/react-hover-card",
            valid_version: "1.1.15",
            excluded_versions: &[None, Some("0.9.0"), Some("2.0.0")],
            alias_prefix: "HoverCard",
            has_sub: false,
        },
    ];

    for family in families {
        let p = family.alias_prefix;
        let sub_section = if family.has_sub {
            format!(
                r#"
export function WithSubmenu() {{
  return (
    <Primitive.Root defaultOpen>
      <Primitive.Portal>
        <Primitive.Content>
          <p>Outer menu</p>
          <Primitive.Sub>
            <Primitive.SubTrigger>More</Primitive.SubTrigger>
            <Primitive.Portal>
              <Primitive.SubContent><p>Closed sub</p></Primitive.SubContent>
            </Primitive.Portal>
          </Primitive.Sub>
          <{p}Sub defaultOpen>
            <{p}Portal>
              <{p}SubContent><p>Open sub</p></{p}SubContent>
            </{p}Portal>
          </{p}Sub>
        </Primitive.Content>
      </Primitive.Portal>
    </Primitive.Root>
  );
}}
"#
            )
        } else {
            String::new()
        };
        let sub_imports = if family.has_sub {
            format!("{p}Sub, {p}SubContent,")
        } else {
            String::new()
        };
        let source = format!(
            r#"
import {{useState}} from 'react';
import * as Primitive from '{pkg}';
import {{
  {p},
  {p}Portal,
  {p}Content,
  {sub_imports}
}} from '{pkg}';

export function Closed() {{
  const [open, setOpen] = useState(false);
  return (
    <Primitive.Root open={{open}} onOpenChange={{setOpen}}>
      <Primitive.Trigger>Trigger label</Primitive.Trigger>
      <Primitive.Portal>
        <Primitive.Content><p>Closed body</p></Primitive.Content>
      </Primitive.Portal>
    </Primitive.Root>
  );
}}

export function Uncontrolled() {{
  return (
    <{p}>
      <{p}Portal>
        <{p}Content><p>Uncontrolled body</p></{p}Content>
      </{p}Portal>
    </{p}>
  );
}}

export function InitiallyOpen() {{
  return (
    <{p} defaultOpen modal={{false}}>
      <{p}Portal>
        <{p}Content><p>Open body</p></{p}Content>
      </{p}Portal>
    </{p}>
  );
}}

export function Unknown({{open}}: any) {{
  return (
    <{p} open={{open}}>
      <{p}Content><p>Unknown body</p></{p}Content>
    </{p}>
  );
}}

export function DirectForced() {{
  return (
    <{p} open={{false}}>
      <{p}Content forceMount><p>Direct forced</p></{p}Content>
    </{p}>
  );
}}

export function PortalForced() {{
  return (
    <{p} open={{false}}>
      <{p}Portal forceMount>
        <{p}Content><p>Portal forced</p></{p}Content>
      </{p}Portal>
    </{p}>
  );
}}
{sub_section}
"#,
            pkg = family.package,
        );

        let dir = fixture_with_packages(&[(family.package, family.valid_version)], &source);
        let model = extract_model(dir.path());

        let closed = expand(&model, "Closed", InputValues::default());
        assert!(
            expanded_text(&closed).contains("Trigger label"),
            "{}: trigger remains visible",
            family.package
        );
        assert!(
            !expanded_text(&closed).contains("Closed body"),
            "{}: closed content must be omitted",
            family.package
        );

        let mut values = InputValues::default();
        values
            .slots
            .insert(slot_id(&model, "Closed", "open"), Value::Bool(true));
        let opened = expand(&model, "Closed", values);
        assert!(
            expanded_text(&opened).contains("Closed body"),
            "{}: setting open slot mounts content",
            family.package
        );

        assert!(
            !expanded_text(&expand(&model, "Uncontrolled", InputValues::default()))
                .contains("Uncontrolled body"),
            "{}: uncontrolled alias root defaults to closed",
            family.package
        );
        assert!(
            expanded_text(&expand(&model, "InitiallyOpen", InputValues::default()))
                .contains("Open body"),
            "{}: defaultOpen alias root mounts content even with modal=false",
            family.package
        );

        let unknown = expand(&model, "Unknown", InputValues::default());
        assert!(
            unknown.report.placeholders > 0,
            "{}: unknown open state produces placeholder",
            family.package
        );
        assert!(!expanded_text(&unknown).contains("Unknown body"));

        assert!(
            expanded_text(&expand(&model, "DirectForced", InputValues::default()))
                .contains("Direct forced"),
            "{}: direct forceMount keeps content mounted",
            family.package
        );
        assert!(
            expanded_text(&expand(&model, "PortalForced", InputValues::default()))
                .contains("Portal forced"),
            "{}: portal forceMount is inherited by content",
            family.package
        );

        if family.has_sub {
            let sub = expand(&model, "WithSubmenu", InputValues::default());
            let text = expanded_text(&sub);
            assert!(text.contains("Outer menu"));
            assert!(text.contains("More"));
            assert!(
                !text.contains("Closed sub"),
                "{}: closed Sub must omit SubContent while outer menu is open",
                family.package
            );
            assert!(
                text.contains("Open sub"),
                "{}: defaultOpen Sub must mount SubContent",
                family.package
            );
        }

        for excluded in family.excluded_versions {
            let pkgs: Vec<(&str, &str)> = (*excluded)
                .into_iter()
                .map(|v| (family.package, v))
                .collect();
            let dir = fixture_with_packages(&pkgs, &source);
            let model = extract_model(dir.path());
            let closed = expand(&model, "Closed", InputValues::default());
            assert!(
                expanded_text(&closed).contains("Closed body"),
                "{} version {excluded:?} must keep external elements",
                family.package
            );
        }
    }
}

#[test]
fn context_menu_root_has_no_default_open_while_sub_supports_default_open() {
    let source = r#"
import {useState} from 'react';
import * as ContextMenuPrimitive from '@radix-ui/react-context-menu';
import {
  ContextMenu,
  ContextMenuPortal,
  ContextMenuContent,
  ContextMenuSub,
  ContextMenuSubContent,
} from '@radix-ui/react-context-menu';

export function Closed() {
  return (
    <ContextMenuPrimitive.Root>
      <ContextMenuPrimitive.Trigger>Right click area</ContextMenuPrimitive.Trigger>
      <ContextMenuPrimitive.Portal>
        <ContextMenuPrimitive.Content><p>Context closed</p></ContextMenuPrimitive.Content>
      </ContextMenuPrimitive.Portal>
    </ContextMenuPrimitive.Root>
  );
}

export function DefaultOpenIgnoredOnRoot() {
  return (
    <ContextMenu defaultOpen>
      <ContextMenuContent><p>Still closed</p></ContextMenuContent>
    </ContextMenu>
  );
}

export function ControlledOpenWithSub() {
  const [open, setOpen] = useState(true);
  return (
    <ContextMenu open={open} onOpenChange={setOpen}>
      <ContextMenuPortal>
        <ContextMenuContent>
          <p>Context open</p>
          <ContextMenuSub>
            <ContextMenuSubContent><p>Closed sub</p></ContextMenuSubContent>
          </ContextMenuSub>
          <ContextMenuSub defaultOpen>
            <ContextMenuSubContent><p>Open sub</p></ContextMenuSubContent>
          </ContextMenuSub>
        </ContextMenuContent>
      </ContextMenuPortal>
    </ContextMenu>
  );
}

export function Unknown({open}: any) {
  return (
    <ContextMenu open={open}>
      <ContextMenuContent><p>Unknown context</p></ContextMenuContent>
    </ContextMenu>
  );
}

export function PortalForced() {
  return (
    <ContextMenu>
      <ContextMenuPortal forceMount>
        <ContextMenuContent><p>Forced context</p></ContextMenuContent>
      </ContextMenuPortal>
    </ContextMenu>
  );
}
"#;
    let dir = fixture_with_packages(&[("@radix-ui/react-context-menu", "2.2.16")], source);
    let model = extract_model(dir.path());

    let closed = expand(&model, "Closed", InputValues::default());
    assert!(expanded_text(&closed).contains("Right click area"));
    assert!(!expanded_text(&closed).contains("Context closed"));

    let ignored = expand(&model, "DefaultOpenIgnoredOnRoot", InputValues::default());
    assert!(
        !expanded_text(&ignored).contains("Still closed"),
        "ContextMenu Root does not accept defaultOpen"
    );

    let open = expand(&model, "ControlledOpenWithSub", InputValues::default());
    let open_text = expanded_text(&open);
    assert!(open_text.contains("Context open"));
    assert!(!open_text.contains("Closed sub"));
    assert!(open_text.contains("Open sub"));

    let mut close_values = InputValues::default();
    close_values.slots.insert(
        slot_id(&model, "ControlledOpenWithSub", "open"),
        Value::Bool(false),
    );
    let toggled_closed = expand(&model, "ControlledOpenWithSub", close_values);
    assert!(!expanded_text(&toggled_closed).contains("Context open"));

    let unknown = expand(&model, "Unknown", InputValues::default());
    assert!(unknown.report.placeholders > 0);
    assert!(!expanded_text(&unknown).contains("Unknown context"));

    let forced = expand(&model, "PortalForced", InputValues::default());
    assert!(expanded_text(&forced).contains("Forced context"));

    for excluded in [None, Some("0.9.0"), Some("1.9.0"), Some("3.0.0")] {
        let pkgs: Vec<(&str, &str)> = excluded
            .into_iter()
            .map(|v| ("@radix-ui/react-context-menu", v))
            .collect();
        let dir = fixture_with_packages(&pkgs, source);
        let model = extract_model(dir.path());
        let closed = expand(&model, "Closed", InputValues::default());
        assert!(
            expanded_text(&closed).contains("Context closed"),
            "version {excluded:?} must keep external elements"
        );
    }
}

#[test]
fn menubar_gates_menu_content_by_selected_value_and_sub_by_open() {
    let source = r#"
import {useState} from 'react';
import * as MenubarPrimitive from '@radix-ui/react-menubar';
import {
  Menubar,
  MenubarMenu,
  MenubarPortal,
  MenubarContent,
  MenubarSub,
  MenubarSubContent,
} from '@radix-ui/react-menubar';

export function Closed() {
  return (
    <MenubarPrimitive.Root>
      <MenubarPrimitive.Menu>
        <MenubarPrimitive.Trigger>File</MenubarPrimitive.Trigger>
        <MenubarPrimitive.Portal>
          <MenubarPrimitive.Content><p>File items</p></MenubarPrimitive.Content>
        </MenubarPrimitive.Portal>
      </MenubarPrimitive.Menu>
    </MenubarPrimitive.Root>
  );
}

export function ControlledSelection() {
  const [value, setValue] = useState('file');
  return (
    <Menubar value={value} onValueChange={setValue}>
      <MenubarMenu value="file">
        <MenubarPortal>
          <MenubarContent>
            <p>File panel</p>
            <MenubarSub>
              <MenubarSubContent><p>Closed sub</p></MenubarSubContent>
            </MenubarSub>
            <MenubarSub defaultOpen>
              <MenubarSubContent><p>Open sub</p></MenubarSubContent>
            </MenubarSub>
          </MenubarContent>
        </MenubarPortal>
      </MenubarMenu>
      <MenubarMenu value="edit">
        <MenubarPortal>
          <MenubarContent><p>Edit panel</p></MenubarContent>
        </MenubarPortal>
      </MenubarMenu>
    </Menubar>
  );
}

export function AutoGeneratedAgainstOpenRoot() {
  return (
    <Menubar defaultValue="file">
      <MenubarMenu>
        <MenubarContent><p>Unmatched auto id</p></MenubarContent>
      </MenubarMenu>
    </Menubar>
  );
}

export function Unknown({value}: any) {
  return (
    <Menubar value={value}>
      <MenubarMenu value="file">
        <MenubarContent><p>Unknown menu</p></MenubarContent>
      </MenubarMenu>
    </Menubar>
  );
}

export function PortalForced() {
  return (
    <Menubar>
      <MenubarMenu value="file">
        <MenubarPortal forceMount>
          <MenubarContent><p>Forced menubar</p></MenubarContent>
        </MenubarPortal>
      </MenubarMenu>
    </Menubar>
  );
}
"#;
    let dir = fixture_with_packages(&[("@radix-ui/react-menubar", "1.1.16")], source);
    let model = extract_model(dir.path());

    let closed = expand(&model, "Closed", InputValues::default());
    assert!(expanded_text(&closed).contains("File"));
    assert!(!expanded_text(&closed).contains("File items"));
    assert!(
        expanded_tags(&closed).iter().any(|tag| tag == "Root"),
        "Menubar Root renders its own div element"
    );

    let file_open = expand(&model, "ControlledSelection", InputValues::default());
    let text = expanded_text(&file_open);
    assert!(text.contains("File panel"));
    assert!(!text.contains("Edit panel"));
    assert!(!text.contains("Closed sub"));
    assert!(text.contains("Open sub"));

    let mut edit_values = InputValues::default();
    edit_values.slots.insert(
        slot_id(&model, "ControlledSelection", "value"),
        Value::String("edit".to_owned()),
    );
    let edit_open = expand(&model, "ControlledSelection", edit_values);
    let edit_text = expanded_text(&edit_open);
    assert!(!edit_text.contains("File panel"));
    assert!(edit_text.contains("Edit panel"));

    let auto = expand(
        &model,
        "AutoGeneratedAgainstOpenRoot",
        InputValues::default(),
    );
    assert!(
        auto.report.placeholders > 0,
        "omitted MenubarMenu value against a non-empty root value cannot be proven equal or unequal"
    );
    assert!(!expanded_text(&auto).contains("Unmatched auto id"));

    let unknown = expand(&model, "Unknown", InputValues::default());
    assert!(unknown.report.placeholders > 0);
    assert!(!expanded_text(&unknown).contains("Unknown menu"));

    let forced = expand(&model, "PortalForced", InputValues::default());
    assert!(expanded_text(&forced).contains("Forced menubar"));

    for excluded in [None, Some("0.9.0"), Some("2.0.0")] {
        let pkgs: Vec<(&str, &str)> = excluded
            .into_iter()
            .map(|v| ("@radix-ui/react-menubar", v))
            .collect();
        let dir = fixture_with_packages(&pkgs, source);
        let model = extract_model(dir.path());
        let closed = expand(&model, "Closed", InputValues::default());
        assert!(
            expanded_text(&closed).contains("File items"),
            "version {excluded:?} must keep external elements"
        );
    }
}

#[test]
fn navigation_menu_gates_item_content_viewport_and_indicator_by_value() {
    let source = r#"
import {useState} from 'react';
import * as NavigationMenuPrimitive from '@radix-ui/react-navigation-menu';
import {
  NavigationMenu,
  NavigationMenuSub,
  NavigationMenuItem,
  NavigationMenuContent,
  NavigationMenuViewport,
  NavigationMenuIndicator,
} from '@radix-ui/react-navigation-menu';

export function Closed() {
  return (
    <NavigationMenuPrimitive.Root>
      <NavigationMenuPrimitive.List>
        <NavigationMenuPrimitive.Item>
          <NavigationMenuPrimitive.Trigger>Products</NavigationMenuPrimitive.Trigger>
          <NavigationMenuPrimitive.Content><p>Products dropdown</p></NavigationMenuPrimitive.Content>
        </NavigationMenuPrimitive.Item>
        <NavigationMenuPrimitive.Indicator><span /></NavigationMenuPrimitive.Indicator>
      </NavigationMenuPrimitive.List>
      <NavigationMenuPrimitive.Viewport />
    </NavigationMenuPrimitive.Root>
  );
}

export function ControlledSelection() {
  const [value, setValue] = useState('products');
  return (
    <NavigationMenu value={value} onValueChange={setValue}>
      <NavigationMenuItem value="products">
        <NavigationMenuContent><p>Products panel</p></NavigationMenuContent>
      </NavigationMenuItem>
      <NavigationMenuItem value="docs">
        <NavigationMenuContent><p>Docs panel</p></NavigationMenuContent>
      </NavigationMenuItem>
      <NavigationMenuIndicator />
      <NavigationMenuViewport />
    </NavigationMenu>
  );
}

export function SubMenuRoot() {
  return (
    <NavigationMenuSub defaultValue="guides">
      <NavigationMenuItem value="guides">
        <NavigationMenuContent><p>Guides panel</p></NavigationMenuContent>
      </NavigationMenuItem>
      <NavigationMenuItem value="api">
        <NavigationMenuContent><p>API panel</p></NavigationMenuContent>
      </NavigationMenuItem>
    </NavigationMenuSub>
  );
}

export function Unknown({value}: any) {
  return (
    <NavigationMenu value={value}>
      <NavigationMenuItem value="products">
        <NavigationMenuContent><p>Unknown nav</p></NavigationMenuContent>
      </NavigationMenuItem>
      <NavigationMenuViewport />
    </NavigationMenu>
  );
}

export function Forced() {
  return (
    <NavigationMenu>
      <NavigationMenuItem value="products">
        <NavigationMenuContent forceMount><p>Forced nav</p></NavigationMenuContent>
      </NavigationMenuItem>
      <NavigationMenuViewport forceMount />
    </NavigationMenu>
  );
}
"#;
    let dir = fixture_with_packages(&[("@radix-ui/react-navigation-menu", "1.2.14")], source);
    let model = extract_model(dir.path());

    let closed = expand(&model, "Closed", InputValues::default());
    let closed_tags = expanded_tags(&closed);
    assert!(expanded_text(&closed).contains("Products"));
    assert!(!expanded_text(&closed).contains("Products dropdown"));
    assert!(closed_tags.iter().any(|tag| tag == "Root"));
    assert!(closed_tags.iter().any(|tag| tag == "Item"));
    assert!(!closed_tags.iter().any(|tag| tag == "Viewport"));
    assert!(!closed_tags.iter().any(|tag| tag == "Indicator"));

    let open = expand(&model, "ControlledSelection", InputValues::default());
    let open_tags = expanded_tags(&open);
    assert!(expanded_text(&open).contains("Products panel"));
    assert!(!expanded_text(&open).contains("Docs panel"));
    assert!(open_tags.iter().any(|tag| tag == "NavigationMenuViewport"));
    assert!(open_tags.iter().any(|tag| tag == "NavigationMenuIndicator"));

    let mut docs_values = InputValues::default();
    docs_values.slots.insert(
        slot_id(&model, "ControlledSelection", "value"),
        Value::String("docs".to_owned()),
    );
    let docs = expand(&model, "ControlledSelection", docs_values);
    assert!(!expanded_text(&docs).contains("Products panel"));
    assert!(expanded_text(&docs).contains("Docs panel"));

    let sub = expand(&model, "SubMenuRoot", InputValues::default());
    assert!(expanded_text(&sub).contains("Guides panel"));
    assert!(!expanded_text(&sub).contains("API panel"));

    let unknown = expand(&model, "Unknown", InputValues::default());
    assert!(unknown.report.placeholders > 0);
    assert!(!expanded_text(&unknown).contains("Unknown nav"));

    let forced = expand(&model, "Forced", InputValues::default());
    assert!(expanded_text(&forced).contains("Forced nav"));
    assert!(
        expanded_tags(&forced)
            .iter()
            .any(|tag| tag == "NavigationMenuViewport")
    );

    for excluded in [None, Some("0.9.0"), Some("2.0.0")] {
        let pkgs: Vec<(&str, &str)> = excluded
            .into_iter()
            .map(|v| ("@radix-ui/react-navigation-menu", v))
            .collect();
        let dir = fixture_with_packages(&pkgs, source);
        let model = extract_model(dir.path());
        let closed = expand(&model, "Closed", InputValues::default());
        assert!(
            expanded_text(&closed).contains("Products dropdown"),
            "version {excluded:?} must keep external elements"
        );
    }
}

#[test]
fn tabs_gates_content_by_selected_value_and_force_mount() {
    let source = r#"
import {useState} from 'react';
import * as TabsPrimitive from '@radix-ui/react-tabs';
import {Tabs, TabsContent} from '@radix-ui/react-tabs';

export function Unselected() {
  return (
    <TabsPrimitive.Root>
      <TabsPrimitive.List>
        <TabsPrimitive.Trigger value="account">Account</TabsPrimitive.Trigger>
      </TabsPrimitive.List>
      <TabsPrimitive.Content value="account"><p>Account copy</p></TabsPrimitive.Content>
    </TabsPrimitive.Root>
  );
}

export function DefaultSelected() {
  return (
    <Tabs defaultValue="account">
      <TabsContent value="account"><p>Account tab</p></TabsContent>
      <TabsContent value="password"><p>Password tab</p></TabsContent>
    </Tabs>
  );
}

export function Controlled() {
  const [tab, setTab] = useState('account');
  return (
    <Tabs value={tab} onValueChange={setTab}>
      <TabsContent value="account"><p>Controlled account</p></TabsContent>
      <TabsContent value="password"><p>Controlled password</p></TabsContent>
    </Tabs>
  );
}

export function Unknown({tab}: any) {
  return (
    <Tabs value={tab}>
      <TabsContent value="account"><p>Unknown tab</p></TabsContent>
    </Tabs>
  );
}

export function ForcedInactive() {
  return (
    <Tabs defaultValue="account">
      <TabsContent value="password" forceMount><p>Forced password</p></TabsContent>
    </Tabs>
  );
}
"#;
    let dir = fixture_with_packages(&[("@radix-ui/react-tabs", "1.1.13")], source);
    let model = extract_model(dir.path());

    let unselected = expand(&model, "Unselected", InputValues::default());
    assert!(expanded_text(&unselected).contains("Account"));
    assert!(!expanded_text(&unselected).contains("Account copy"));
    assert!(expanded_tags(&unselected).iter().any(|tag| tag == "Root"));

    let default_selected = expand(&model, "DefaultSelected", InputValues::default());
    assert!(expanded_text(&default_selected).contains("Account tab"));
    assert!(!expanded_text(&default_selected).contains("Password tab"));

    let controlled_account = expand(&model, "Controlled", InputValues::default());
    assert!(expanded_text(&controlled_account).contains("Controlled account"));
    assert!(!expanded_text(&controlled_account).contains("Controlled password"));

    let mut password_values = InputValues::default();
    password_values.slots.insert(
        slot_id(&model, "Controlled", "tab"),
        Value::String("password".to_owned()),
    );
    let controlled_password = expand(&model, "Controlled", password_values);
    assert!(!expanded_text(&controlled_password).contains("Controlled account"));
    assert!(expanded_text(&controlled_password).contains("Controlled password"));

    let unknown = expand(&model, "Unknown", InputValues::default());
    assert!(unknown.report.placeholders > 0);
    assert!(!expanded_text(&unknown).contains("Unknown tab"));

    let forced = expand(&model, "ForcedInactive", InputValues::default());
    assert!(expanded_text(&forced).contains("Forced password"));

    for excluded in [None, Some("0.9.0"), Some("2.0.0")] {
        let pkgs: Vec<(&str, &str)> = excluded
            .into_iter()
            .map(|v| ("@radix-ui/react-tabs", v))
            .collect();
        let dir = fixture_with_packages(&pkgs, source);
        let model = extract_model(dir.path());
        let unselected = expand(&model, "Unselected", InputValues::default());
        assert!(
            expanded_text(&unselected).contains("Account copy"),
            "version {excluded:?} must keep external elements"
        );
    }
}

#[test]
fn umbrella_package_covers_all_radix_families_and_excludes_unverified_0_x() {
    let source = r#"
import {
  Dialog,
  AlertDialog,
  DropdownMenu,
  Popover,
  Tooltip,
  HoverCard,
  ContextMenu,
  Menubar,
  NavigationMenu,
  Tabs,
} from 'radix-ui';

export function AllClosed() {
  return (
    <main>
      <Dialog.Dialog><Dialog.DialogContent><p>dialog-closed</p></Dialog.DialogContent></Dialog.Dialog>
      <AlertDialog.Root><AlertDialog.Content><p>alert-closed</p></AlertDialog.Content></AlertDialog.Root>
      <DropdownMenu.Root><DropdownMenu.Content><p>dropdown-closed</p></DropdownMenu.Content></DropdownMenu.Root>
      <Popover.Root><Popover.Content><p>popover-closed</p></Popover.Content></Popover.Root>
      <Tooltip.Provider><Tooltip.Root><Tooltip.Content><p>tooltip-closed</p></Tooltip.Content></Tooltip.Root></Tooltip.Provider>
      <HoverCard.Root><HoverCard.Content><p>hover-closed</p></HoverCard.Content></HoverCard.Root>
      <ContextMenu.Root><ContextMenu.Content><p>context-closed</p></ContextMenu.Content></ContextMenu.Root>
      <Menubar.Root><Menubar.Menu><Menubar.Content><p>menubar-closed</p></Menubar.Content></Menubar.Menu></Menubar.Root>
      <NavigationMenu.Root><NavigationMenu.Item><NavigationMenu.Content><p>nav-closed</p></NavigationMenu.Content></NavigationMenu.Item></NavigationMenu.Root>
      <Tabs.Root defaultValue="active"><Tabs.Content value="active"><p>tab-open</p></Tabs.Content><Tabs.Content value="inactive"><p>tab-closed</p></Tabs.Content></Tabs.Root>
    </main>
  );
}

export function AllOpen() {
  return (
    <main>
      <AlertDialog.AlertDialog defaultOpen><AlertDialog.AlertDialogContent><p>alert-open</p></AlertDialog.AlertDialogContent></AlertDialog.AlertDialog>
      <DropdownMenu.Root defaultOpen><DropdownMenu.Content><p>dropdown-open</p></DropdownMenu.Content></DropdownMenu.Root>
      <Popover.Root defaultOpen><Popover.Content><p>popover-open</p></Popover.Content></Popover.Root>
      <Tooltip.Root defaultOpen><Tooltip.Content><p>tooltip-open</p></Tooltip.Content></Tooltip.Root>
      <HoverCard.Root defaultOpen><HoverCard.Content><p>hover-open</p></HoverCard.Content></HoverCard.Root>
      <ContextMenu.Root open={true}><ContextMenu.Content><p>context-open</p></ContextMenu.Content></ContextMenu.Root>
      <Menubar.Root defaultValue="file"><Menubar.Menu value="file"><Menubar.Content><p>menubar-open</p></Menubar.Content></Menubar.Menu></Menubar.Root>
      <NavigationMenu.Root defaultValue="docs"><NavigationMenu.Item value="docs"><NavigationMenu.Content><p>nav-open</p></NavigationMenu.Content></NavigationMenu.Item></NavigationMenu.Root>
    </main>
  );
}
"#;
    let dir = fixture_with_packages(&[("radix-ui", "1.4.3")], source);
    let model = extract_model(dir.path());

    let closed = expanded_text(&expand(&model, "AllClosed", InputValues::default()));
    for omitted in [
        "dialog-closed",
        "alert-closed",
        "dropdown-closed",
        "popover-closed",
        "tooltip-closed",
        "hover-closed",
        "context-closed",
        "menubar-closed",
        "nav-closed",
        "tab-closed",
    ] {
        assert!(
            !closed.contains(omitted),
            "umbrella closed fixture must omit {omitted}"
        );
    }
    assert!(closed.contains("tab-open"));

    let open = expanded_text(&expand(&model, "AllOpen", InputValues::default()));
    for present in [
        "alert-open",
        "dropdown-open",
        "popover-open",
        "tooltip-open",
        "hover-open",
        "context-open",
        "menubar-open",
        "nav-open",
    ] {
        assert!(
            open.contains(present),
            "umbrella open fixture must mount {present}"
        );
    }

    let unverified = fixture_with_packages(&[("radix-ui", "0.9.0")], source);
    let unverified_model = extract_model(unverified.path());
    let unverified_closed = expanded_text(&expand(
        &unverified_model,
        "AllClosed",
        InputValues::default(),
    ));
    for kept in [
        "dialog-closed",
        "alert-closed",
        "dropdown-closed",
        "popover-closed",
        "tooltip-closed",
        "hover-closed",
        "context-closed",
        "menubar-closed",
        "nav-closed",
        "tab-closed",
    ] {
        assert!(
            unverified_closed.contains(kept),
            "radix-ui 0.9.0 must remain unverified and keep {kept}"
        );
    }
}

#[test]
fn rest_spread_wrappers_forward_state_for_boolean_and_value_selected_families() {
    let source = r#"
import {useState} from 'react';
import * as PopoverPrimitive from '@radix-ui/react-popover';
import * as TabsPrimitive from '@radix-ui/react-tabs';

function Popover({...props}: any) {
  return <PopoverPrimitive.Root {...props} />;
}
function PopoverContent({children, ...props}: any) {
  return (
    <PopoverPrimitive.Portal>
      <PopoverPrimitive.Content {...props}>{children}</PopoverPrimitive.Content>
    </PopoverPrimitive.Portal>
  );
}
function Tabs({...props}: any) {
  return <TabsPrimitive.Root {...props} />;
}
function TabsContent({...props}: any) {
  return <TabsPrimitive.Content {...props} />;
}

export function Wrapped() {
  const [open, setOpen] = useState(false);
  const [tab, setTab] = useState('first');
  return (
    <div>
      <Popover open={open} onOpenChange={setOpen}>
        <PopoverContent><p>Wrapped popover</p></PopoverContent>
      </Popover>
      <Tabs value={tab} onValueChange={setTab}>
        <TabsContent value="first"><p>First wrapped tab</p></TabsContent>
        <TabsContent value="second"><p>Second wrapped tab</p></TabsContent>
      </Tabs>
    </div>
  );
}
"#;
    let dir = fixture_with_packages(
        &[
            ("@radix-ui/react-popover", "1.1.15"),
            ("@radix-ui/react-tabs", "1.1.13"),
        ],
        source,
    );
    let model = extract_model(dir.path());

    let default_text = expanded_text(&expand(&model, "Wrapped", InputValues::default()));
    assert!(!default_text.contains("Wrapped popover"));
    assert!(default_text.contains("First wrapped tab"));
    assert!(!default_text.contains("Second wrapped tab"));

    let mut values = InputValues::default();
    values
        .slots
        .insert(slot_id(&model, "Wrapped", "open"), Value::Bool(true));
    values.slots.insert(
        slot_id(&model, "Wrapped", "tab"),
        Value::String("second".to_owned()),
    );
    let toggled_text = expanded_text(&expand(&model, "Wrapped", values));
    assert!(toggled_text.contains("Wrapped popover"));
    assert!(!toggled_text.contains("First wrapped tab"));
    assert!(toggled_text.contains("Second wrapped tab"));
}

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
    <Pick.Item value="x">Decoration<Pick.ItemText>Chosen label</Pick.ItemText></Pick.Item>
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
        assert!(!text.contains("Decoration") && !text.contains("Other label"));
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

#[test]
fn default_host_is_instance_local_and_requires_proven_non_delegation() {
    let source = r#"
import { Select as Picker } from 'radix-ui';
function Wrapper({...props}: any) { return <Picker.Trigger {...props} />; }
export function Plain() { return <Wrapper>Text</Wrapper>; }
export function Disabled() { return <Wrapper asChild={false}>Text</Wrapper>; }
export function Delegated() { return <Wrapper asChild><a>Text</a></Wrapper>; }
export function Dynamic({flag}: any) { return <Wrapper asChild={flag}>Text</Wrapper>; }
export function Polymorphic() { return <Wrapper as="div">Text</Wrapper>; }
export function Overridden() { return <Wrapper asChild={false} {...{asChild: true}}>Text</Wrapper>; }
export function Unknown({props}: any) { return <Picker.Trigger {...props} asChild={false}>Text</Picker.Trigger>; }
"#;
    let dir = fixture_with_packages(&[("radix-ui", "1.8.1")], source);
    fs::write(
        dir.path().join("built.css"),
        "button { display: flex } svg { display: block }",
    )
    .expect("built CSS");
    let model = dui_lang_typescript::extract_in_context(
        dir.path(),
        Path::new("App.tsx"),
        Some(Path::new("built.css")),
        None,
        None,
    )
    .expect("extract");
    sm::validate(&model).expect("valid source model");
    for name in [
        "Plain",
        "Disabled",
        "Delegated",
        "Dynamic",
        "Polymorphic",
        "Overridden",
        "Unknown",
    ] {
        let expanded = expand(&model, name, InputValues::default());
        let sm::Node::Element(element) = &expanded.model.components[0].root else {
            panic!("missing {name}")
        };
        assert_eq!(element.tag, "Select.Trigger");
        assert_eq!(element.module.as_deref(), Some("radix-ui"));
        let proven = element.style.iter().any(|s| {
            s.property == sm::StyleProperty::Display
                && matches!(&s.value, sm::StyleValue::Keyword { value } if value == "flex")
        });
        assert_eq!(
            proven,
            matches!(name, "Plain" | "Disabled"),
            "{name}: {:?}",
            element.style
        );
    }
}
