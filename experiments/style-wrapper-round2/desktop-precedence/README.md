# Desktop style.winner and style.default

Read-only check of the staged WinUI, WPF, GTK, and GPUI cells in `experiments/platform-style-rules/platforms/next/`. Public docs and upstream source only. No WinUI, WPF, GTK, or GPUI process was run, and no screenshot was taken. The “staged” quotations below refer to the data before this audit. The corrected definitions are in the [proposed columns](../../platform-style-rules/platforms/next/).

The form `bx_b2433yv3` (`dui-render-forms`, small) was resumed with `--no-env` and `--ttl 1800`. Inbound stayed boat-only. Start-log counts before that resume were 0 / 29 / 129 against the 8 / 45 / 150 guard. Included hours remaining were 305.81 of 555.56. Fetches used public HTTPS only.

## Version pins

| Target | Staged pin | What the public source says |
| --- | --- | --- |
| WPF | .NET 11, GA 2026-11-10 | The [.NET 11 overview](https://learn.microsoft.com/en-us/dotnet/core/whats-new/dotnet-11/overview) has `ms.date` 2026-11-10 and says it was updated for the GA release. The [precedence article](https://learn.microsoft.com/en-us/dotnet/desktop/wpf/properties/dependency-property-value-precedence) has no .NET 11 moniker (`ms.date` 2024-10-24, `updated_at` 2025-08-27, git `7cf14527a627b58f7c0e7ec01464d417495fd8b4`). [What's new in WPF for .NET 11](https://learn.microsoft.com/en-us/dotnet/desktop/wpf/whats-new/net110) is still the RC 1 page and does not mention precedence. |
| WinUI | Windows App SDK 2.7.0, 2026-11-17, view `windows-app-sdk-2.0` | The [stable-channel table](https://learn.microsoft.com/en-us/windows/apps/windows-app-sdk/stable-channel) lists 2.0 released 2026-04-29, latest patch 2.7.0 on 2026-11-17. The [downloads page](https://learn.microsoft.com/en-us/windows/apps/windows-app-sdk/downloads) lists the same 2.7.0 date. `windows-app-sdk-2.0` is the 2.0 API view, not a separate 2.7 view. |
| GTK | 4.24.1 as published by docs.gtk.org/gtk4 | [docs.gtk.org/gtk4](https://docs.gtk.org/gtk4/) says API 4.0 and library 4.24.1. Tag `4.24.1` is commit `2ea935e3ec680fb122f245b28e18c3495df8c344` (2026-10-01). `meson.build` at that tag sets `version: '4.24.1'`. |
| GPUI | 0.2.2, published 2025-10-22, Taffy 0.9.0 | [crates.io](https://crates.io/api/v1/crates/gpui/0.2.2) `created_at` is 2025-10-22. Crate checksum `979b45cfa6ec723b6f42330915a1b3769b930d02b2d505f9697f8ca602bee707`. `Cargo.toml` pins `taffy` to `=0.9.0` and `gpui_refineable` to 0.2.2. |

## WPF

Staged `style.winner`: coercion, animation, local value, template, style, inheritance, then metadata default.

The precedence article's own example is the conflicting case. A `Button` sets `Background` locally to red, a style setter sets blue, and an `IsMouseOver` style trigger sets yellow. The article says the button stays red, including while the pointer is over it, because a local value outranks both the trigger and the setter. With the local value removed, the trigger wins while the pointer is over the button and the setter wins otherwise.

That article's list, highest first, is longer than the staged sentence:

1. Property system coercion. It constrains the value, including a running animation, and the base value is kept so a lifted constraint can return to it.
2. Active animations, or animations with a Hold behavior. `FillBehavior.Stop` returns the property to the base value when the animation ends.
3. Local values. A binding or resource has this same rank.
4. TemplatedParent template values: triggers, then property sets. This rank applies to objects the template created.
5. Implicit styles. The article limits this item to the `Style` property. Lookup does not use theme dictionaries.
6. Style triggers from a page or application style.
7. Template triggers from a directly applied template or from a template in a page or application style.
8. Style setters from a page or application style.
9. Theme style: active triggers, then setters.
10. Inheritance, only for properties whose metadata enables it.
11. Metadata default. For an inherited property that nobody set, the parent's metadata default is used instead of the child's.

The collapsed "template, then style" order is the false case. Item 6 is above item 7, so a page or application style trigger beats a template trigger on the same property of the control. `ClearValue` removes only the local value. A theme style can then show through. It does not jump to the metadata default.

Staged `style.default` is right that there is no CSS `unset`, and right that an inheritable property consults the parent before the metadata default. Inheritance is off unless `FrameworkPropertyMetadata.Inherits` is set. The [inheritance article](https://learn.microsoft.com/en-us/dotnet/desktop/wpf/properties/property-value-inheritance) (`ms.date` 2024-10-24) says a local value, style, template, or binding on the child blocks the parent, and that inheritance through a non-attached property across some tree boundaries is undefined. A `Frame` blocks inheritance.

Revised loss text:

- `style.winner` read `DependencyProperty precedence`, draw `resolve-precedence`. Coercion constrains the value. Then an active or Hold animation, a local value, TemplatedParent triggers, TemplatedParent property sets, an implicit style only for the `Style` property, style triggers, template triggers, style setters, the theme style, inheritance when `Inherits` is set, then the metadata default. A style trigger beats a template trigger. This is not CSS specificity.
- `style.default` read `FrameworkPropertyMetadata.Inherits`, draw `resolve-default`. Inheritance runs only when `Inherits` is true and no higher value is present. If no ancestor sets the property, the parent's metadata default is used. `ClearValue` removes the local value only. There is no CSS `unset`.

## WinUI

Staged `style.winner` matches the five-step list in [Dependency properties overview](https://learn.microsoft.com/en-us/windows/apps/develop/platform/xaml/dependency-properties-overview), fetched with `view=windows-app-sdk-2.0`. Highest first:

1. Animated values: active animations, visual state animations, or a `HoldEnd` animation. A `HoldEnd` animation keeps beating a local value until the animation is removed.
2. Local value. A binding or static resource used as a local value has this rank, and a later local value erases that binding.
3. Templated properties, only for objects a `ControlTemplate` or `DataTemplate` created.
4. Style setters from page or application resources.
5. Metadata default.

Conflicting case from that section: a style or template sets the background, and the instance also sets it locally. The local value wins.

The same section's templated-properties note is the false case for a strict local-then-template rank. If the template does not expose a `TemplateBinding` for a property that instances are expected to set, the template value can override the local value. The page does not put coercion or property inheritance in this list. It also does not say that a discrete visual-state `Setter` is an animated value. Only visual-state animations are named in item 1.

Staged `style.default` says the metadata default applies when nothing higher is set, and that there is no inherit-versus-initial keyword. The keyword half matches this page: the page has no CSS `initial`, `inherit`, or `unset`. The default half is too broad. The same page says `DataContext` stays null until it is set or inherited, and the binding section says a child can inherit `DataContext` from a parent `FrameworkElement` even when the child is not a `FrameworkElement`. `ClearValue` removes the local value so that another participant, such as a style setter, can apply. It does not force the metadata default.

Revised loss text:

- `style.winner` read `property precedence`, draw `resolve-precedence`. The documented order is animated value, including `HoldEnd`, then local value, templated property, style setter, then metadata default. A local value beats a style setter. A template that omits `TemplateBinding` can override a local value. This is not CSS specificity.
- `style.default` read `PropertyMetadata default`, draw `resolve-default`. With no higher value, the metadata default applies. `DataContext` stays null until it is set or inherited from a parent `FrameworkElement`. `ClearValue` removes the local value and can reveal a style setter. There is no `inherit` or `initial` keyword.

## GTK

Staged `style.winner` says GTK resolves style nodes in the documented subset and does not implement web cascade origin and specificity. The [CSS overview at tag 4.24.1](https://gitlab.gnome.org/GNOME/gtk/-/blob/4.24.1/docs/reference/gtk/css-overview.md) is the page [docs.gtk.org publishes](https://docs.gtk.org/gtk4/css-overview.html). It says selectors work very similarly to the web, lists selector-level 3 and 4 patterns, and notes that `:focus-within` and `:focus-visible` are also set on ancestors, unlike CSS. It stops there. It does not document origin, importance, or layers.

The implementation does compute specificity. [`_gtk_css_selector_get_specificity`](https://gitlab.gnome.org/GNOME/gtk/-/blob/4.24.1/gtk/gtkcssselector.c#L1730) says it computes specificity according to CSS 2.1, as id count, then class count, then element count. [`gtk_css_provider_compare_rule`](https://gitlab.gnome.org/GNOME/gtk/-/blob/4.24.1/gtk/gtkcssprovider.c#L1549) sorts one provider's rules with that compare and returns 0 when specificity ties, so source order is not a sort key. Lookup walks the matches from the end and sets a property only while it is still missing, so the highest-specificity rule in that provider supplies each property.

Provider priority is a separate rank and it beats specificity. [`gtkstyleprovider.h`](https://gitlab.gnome.org/GNOME/gtk/-/blob/4.24.1/gtk/gtkstyleprovider.h) defines fallback 1, theme 200, settings 400, application 600, and user 800. The fallback comment says a theme can override fallback styling with a catch-all `* {}` rule. [`gtk_style_cascade_add_provider`](https://gitlab.gnome.org/GNOME/gtk/-/blob/4.24.1/gtk/gtkstylecascade.c#L322) keeps providers in ascending priority, and the iterator yields the highest priority first. [`gtk_style_context_add_provider_for_display`](https://gitlab.gnome.org/GNOME/gtk/-/blob/4.24.1/gtk/gtkstyleprovider.c#L190) says a lower number is used earlier in style construction. `gtkcssprovider.c` has no `!important` handling.

Conflicting case, from those sources, not from a pixel run: an application provider at priority 600 contains `* { color: red }`, and a theme provider at priority 200 contains `button.suggested-action { color: blue }`. The application provider is consulted first and sets `color`, so the theme rule does not replace it. The expected value is red. Inside one provider, `button { color: blue }` loses to `button.suggested-action { color: red }` because the class adds specificity.

That second result is the false case for "does not implement specificity."

Staged `style.default` says `GtkSettings` and CSS initial values supply defaults, and that there is no CSS `inherit` keyword for every property. The keyword claim is false. [`gtk_css_style_property_parse_value`](https://gitlab.gnome.org/GNOME/gtk/-/blob/4.24.1/gtk/gtkcssstyleproperty.c#L126) accepts `initial`, `inherit`, and `unset` on every style property. [`gtk_css_value_unset_compute`](https://gitlab.gnome.org/GNOME/gtk/-/blob/4.24.1/gtk/gtkcssunsetvalue.c#L39) treats `unset` as `inherit` when the property's inherit flag is set, and as `initial` otherwise. In [`gtkcssstylepropertyimpl.c`](https://gitlab.gnome.org/GNOME/gtk/-/blob/4.24.1/gtk/gtkcssstylepropertyimpl.c#L874), `color` inherits and its initial value is white. `background-color` does not inherit and its initial value is transparent. `line-height` inherits. `GtkSettings` is the provider at priority 400. It is not this keyword rule.

Conflicting case: `color: unset` on a node computes as inherit. `background-color: unset` on a node computes as the initial transparent value.

Revised loss text:

- `style.winner` read `provider priority and specificity`, draw `resolve-gtk-css`. A higher provider priority supplies a property before a lower-priority provider is consulted, so priority beats selector specificity. Inside one provider, specificity is CSS 2.1: id, then class, then element. The CSS overview does not document origin, importance, or layers, and the provider source has no `!important`.
- `style.default` read `initial, inherit, and unset`, draw `resolve-css-keyword`. Every style property accepts those three keywords. `unset` follows the property inherit flag. `color` inherits and starts white. `background-color` does not inherit and starts transparent. `GtkSettings` is the priority-400 provider, not this keyword rule.

## GPUI

Staged `style.winner` says `Cascade` merges refinements in slot order, later slots override earlier ones, slot 0 is the base, and the API does not compute CSS specificity.

`Cascade<S>` is real on the gpui 0.2.2 docs page because [`gpui.rs`](https://docs.rs/crate/gpui/0.2.2/source/src/gpui.rs) does `pub use refineable::*`. The type lives in [gpui_refineable 0.2.2](https://docs.rs/gpui_refineable/0.2.2/src/gpui_refineable/refineable.rs.html#80). Its comment matches the staged sentence: later entries take precedence, slot 0 is always present, and `merged` refines slot 0 with each later `Some` slot. `refine` applies only non-empty values. `Cascade::set(slot, None)` drops that whole slot. An empty field does not erase an earlier value. The CSS user-agent/user/author sentence in that comment is an analogy. The type has no specificity.

The gpui 0.2.2 crate source never names `Cascade` except in OpenType font code. Element drawing does not call it. [`Interactivity::compute_style_internal`](https://docs.rs/crate/gpui/0.2.2/source/src/elements/div.rs) starts from `Style::default()` and then calls `style.refine` in this fixed order: base, in-focus when the focus handle is within focus, focus when it is focused, group-hover, hover, drag-over styles, group-active, then active. Hover and group-hover are skipped while a drag is active. Builder call order does not reorder those steps.

Conflicting case, from that function, not from a pixel run: base background red, hover background blue, active background green, and the element is both hovered and clicked. Active is refined after hover, so green wins. Writing `.active` before `.hover` in the builder does not change that. A hover refinement that leaves background empty leaves the red base in place.

That fixed state order is the false case for reading element styles as Cascade slots. Slot 0 and "later slots" describe `gpui_refineable::Cascade`, which this version re-exports and does not use for element drawing.

Staged `style.default` says text style comes from the window when a run does not set one, other properties do not inherit, and there is no CSS `unset`. The keyword half matches: the crate has no `unset`. [`Window::text_style`](https://docs.rs/crate/gpui/0.2.2/source/src/window.rs) starts from `TextStyle::default` and refines every entry on the text-style stack. The default is black, font family `.SystemUIFont`, font size `1rem`, and line height `phi()`. `with_text_style` pushes an element's text refinement only when it is `Some`. A text field the refinement leaves empty keeps the stack value under it, including another text field the same element did set. Box fields do not use that stack. Each element starts again at `Style::default`: background `None`, padding zero, margin zero, display `Block`, flex direction `Row`, flex grow `0`, flex shrink `1`.

Conflicting case: a parent pushes a text color, and a child sets only font size. The child text keeps the parent color. The child's background stays the default `None` even when the parent background is set.

Revised loss text:

- `style.winner` read `StyleRefinement order`, draw `refine-style`. `compute_style_internal` starts at `Style::default`, then refines base, in-focus, focus, group-hover, hover, drag-over, group-active, and active. A later step replaces only fields it sets. Call order does not reorder those steps. Re-exported `Cascade` uses slot 0 as the base and later slots win, and element drawing does not call it. Neither path computes CSS specificity.
- `style.default` read `Window.text_style and Style::default`, draw `resolve-text-style`. Text style starts at `TextStyle::default` and then refines the window stack. A text field left empty keeps the ancestor value. Background, padding, and the other `Style` fields restart from `Style::default` on each element. An empty refinement does not clear an earlier value. There is no `unset` keyword.
