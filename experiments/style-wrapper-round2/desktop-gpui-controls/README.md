# Desktop GPUI controls

Documentary check of the staged `control.edit`, `control.action`, and `navigation.destination` cells for GPUI 0.2.2. No GPUI process was compiled or run. No screenshot was taken. The staged sentences below are the cells in `experiments/platform-style-rules/platforms/next/gpui.json` at the time of this note. That registry was not edited.

Public crate and GitHub bytes were fetched on Boat sandbox `bx_k9kgkryz` (`dui-render-inline`, default size). The shared start log was locked first. Counts of create, fork, and resume were 1 in the last minute, 38 in the last hour, and 144 in the last 24 hours. Caps used were 8, 45, and 150. `planIncluded.vmHoursRemaining` was 300.99 of 555.56, above the 10% floor of 55.56. `nextStartDollars` was 0.

The sandbox had stopped at 2026-11-28T19:33:10.943Z. Resume was accepted at 2026-11-28T19:39:28.303Z, 373 seconds later, so it is inside the 10-minute window. Boat's hour start counter stayed at 26 across that resume. The shared log records `resume-grace`, not a second start. Flags were `--no-env --ttl 1800`. No environment variables and no machine-size change. Inbound stayed `boat-only`. `url` and `desktopUrl` stayed null. `boat host` was not called.

`uname` was `Linux box-node-9465e64c98363fb2 6.8.0-117-generic`. The fetch script did not invoke `cargo` or `rustc`. Stop `stop_aefaaeaf5e45a060` completed unforced at 2026-11-28T19:46:11.276Z. `stoppedAt` is 2026-11-28T19:46:11.221Z. The snapshot Boat marks completed and verified is 2026-11-28T19:46:11.170Z. This resume ran about 403 seconds. The sandbox was left stopped.

## Version pins

| Package | Identity | What was fetched |
| --- | --- | --- |
| `gpui` 0.2.2 | crates.io package and Rust library name `gpui`. Published 2025-10-22T03:56:29.835700Z by `mikayla-maki`. Not yanked. License Apache-2.0. Checksum `979b45cfa6ec723b6f42330915a1b3769b930d02b2d505f9697f8ca602bee707`. | Crate bytes match that checksum. `.cargo_vcs_info.json` records git `69e2130295c2649963eb639fc70b4f2ee8ea1624`, `path_in_vcs` `crates/gpui`, `dirty: true`. Twelve compared files, including `src/input.rs`, `src/window.rs`, `src/elements/div.rs`, `src/app.rs`, `examples/input.rs`, and `examples/window.rs`, are byte-identical to that commit. `taffy` is pinned `=0.9.0`. `refineable` is package `gpui_refineable` 0.2.2. |
| `gpui-pre` 0.3.14 | crates.io package name `gpui-pre`. Rust library name `gpui`. Published 2026-11-23T00:31:21.463445Z by `huacnlee`. Not yanked. License Apache-2.0. Checksum `ab22c23c1304a0b3f34f64568f59a4ce2abbfab3727273a90c66b37924d31089`. | Crate bytes match that checksum and the checksum in `experiments/gpui-web/Cargo.lock`. The tarball has no `.cargo_vcs_info.json`. Normalized `Cargo.toml` sets `name = "gpui-pre"`, authors `Nathan Sobo <nathan@zed.dev>`, and `[package.metadata.gpui-pre]` with `zed-crate = "gpui"`, `zed-version = "0.2.2"`, `zed-rev = "f126950f9d3b62666f97437ae5d4ccac2272c4db"`. `src/input.rs`, `src/window.rs`, `src/elements/div.rs`, and `src/app.rs` are byte-identical to that Zed revision. They are not the gpui 0.2.2 tree. The manifest requests `taffy` `0.15.0` and `refineable` package `gpui-pre-refineable` `=0.3.14`. The research lock resolves `taffy` 0.15.1. This note did not resolve or compile either crate. |

`gpui` 0.2.2 is still the newest crates.io release of the package named `gpui`. `gpui-pre` 0.3.14 is a different package. The research manifests that pin it are `experiments/gpui-web/Cargo.toml` and `experiments/motion/native/Cargo.toml`, both as `gpui = { package = "gpui-pre", version = "=0.3.14" }`. The product crate manifest does not depend on it. Nothing here proposes adding it.

The metadata key `zed-version = "0.2.2"` is the publisher's label. The source files named above match `zed-rev`, which is a later Zed snapshot than publish commit `69e21302`.

## control.edit

Staged read is `ElementInputHandler`. Staged draw is `unsupported`. Staged loss says `ElementInputHandler` is the platform input handler attached with `Window::handle_input` during paint, and that gpui 0.2.2 publishes no text field with value, hint, and enabled.

The second sentence holds. The first sentence merges three types.

`EntityInputHandler` (`src/input.rs:10`) is the trait a view implements. Its methods carry the text, the selection, the marked range, and replacement of a range. `ElementInputHandler<V>` (`src/input.rs:77`) stores `view: Entity<V>` and `element_bounds`. It implements `InputHandler` by calling the entity. `Window::handle_input` (`src/window.rs:3400`) takes `&FocusHandle`, `impl InputHandler`, and `&App`. The doc says to call it during paint. The body asserts the paint phase and pushes `PlatformInputHandler::new(...)` only when `focus_handle.is_focused(self)`. Otherwise it records nothing. `PlatformInputHandler` in this version is `pub(crate)` (`src/platform.rs:853`).

A view can also implement `InputHandler` directly. The key-dispatch test does that and passes `self` to `handle_input` (`src/key_dispatch.rs:742`). `ElementInputHandler` is the adapter for an entity, not the value stored on the frame.

There is no `value`, `hint`, or `enabled` field on `ElementInputHandler`. The only `TextField` hit in this crate is a comment in the macOS platform file about `NSTextField`. `ignore_disabled_input` is a `bool` argument of `selected_text_range`, forwarded to the entity. It is not a widget enabled flag. `colors.rs:17` has a color field named `disabled`. `tab_stop.rs` can skip a disabled tab stop. Neither is an edit-control property.

The official example is `examples/input.rs`, published in the crate and byte-identical to the VCS commit. Its `TextInput` (`examples/input.rs:33`) stores `content` and `placeholder` as `SharedString`, plus a `FocusHandle`. In prepaint, an empty `content` selects the placeholder string and a translucent color (`examples/input.rs:446`). Otherwise it paints `content`. In paint it calls `window.handle_input(&focus_handle, ElementInputHandler::new(bounds, self.input.clone()), cx)` (`examples/input.rs:540`) and paints the shaped line itself. Focus paints the cursor only when `focus_handle.is_focused(window)`. The `Render` impl uses `track_focus`, `on_action` for the `actions!` bindings, and `on_mouse_down` for the caret. Those closures are part of the example, not fields of the handler.

So a typed value and a hint are representable as strings the entity stores and paints. Enabled is not a field of this API. The stock control is absent. The IME callback is a trait implementation registered for one focused frame, not a declarative value.

## control.action

Staged read is `InteractiveElement.on_mouse_down`. Staged draw is `unsupported`. Staged loss says gpui 0.2.2 publishes no `Button` type, and that `on_mouse_down` reports a mouse press without a label, role, or enabled state.

No `struct Button` exists. `examples/tab_stop.rs:51` is a local function named `button` whose return type is `Stateful<Div>`. `examples/window.rs:10` is a local function named `button` returning `impl IntoElement`. Those are examples, not a widget type.

`InteractiveElement` (`src/elements/div.rs:596`) is the stateless handler trait. `on_mouse_down` takes a `MouseButton` and a listener. The input example uses it for the left button. That path is the press.

Activation is a second API. `InteractiveElement::id` returns `Stateful<Self>`. `StatefulInteractiveElement` (`src/elements/div.rs:1041`) is where `on_click` lives (`src/elements/div.rs:1117`). The listener is `Fn(&ClickEvent, &mut Window, &mut App)`. During paint, a left-button `MouseDownEvent` on the hitbox stores the pending press, and the matching `MouseUpEvent` while the hitbox is hovered emits `ClickEvent::Mouse` (`src/elements/div.rs:2134` and `src/elements/div.rs:2234`). When `is_focused` is true, paint also registers a key listener: an unmodified Enter or Space `KeyUpEvent` emits `ClickEvent::Keyboard` (`src/elements/div.rs:2179`). A modified chord does not. `on_mouse_down` alone does not do that keyboard step.

The listener is a closure registered for the frame. It has no label, role, or enabled parameter. A label is a child the app paints. A local action name is either that closure or a separate `actions!` binding. Neither is stored as data on the element.

## navigation.destination

Staged read is `App.open_url`. Staged draw is `unsupported`. Staged loss says `App::open_url` directs the platform browser to a URL, and that gpui 0.2.2 has no destination stack, bound path, or route arguments.

`App::open_url` (`src/app.rs:1078`) takes `&str` and calls `Platform::open_url`. Its doc says it directs the platform's default browser to that URL. `register_url_scheme` and `on_open_urls` are the inbound scheme and the callback for URLs the OS opens. They are not a stack.

`back_stack` does not occur. `MouseButton::Navigate(NavigationDirection)` (`src/interactive.rs:295` and `src/interactive.rs:319`) is the hardware back or forward mouse button on macOS, Windows, X11, and Wayland. It is not an in-window route.

A destination string can be passed to `open_url` or painted as text. Route arguments are not a separate value. A local action can swap which entity the app renders. That swap is application state. The crate does not record it as a back stack.

## What gpui-pre 0.3.14 changes

The three entry points keep the same shape. `Window::handle_input` (`src/window.rs:5885` at Zed `f126950f9d3b62666f97437ae5d4ccac2272c4db`, and the same bytes in the published crate) still takes a focus handle and an `InputHandler`, still runs in paint, and still stores a handler only when that handle is focused. It additionally calls `PlatformInputHandler::with_focus(focus_handle.id)`. `PlatformInputHandler` is public in this package. `ElementInputHandler` still stores only the entity and the bounds.

These edit APIs are new relative to gpui 0.2.2:

- `Window::notify_text_input_changed` and `Window::notify_text_selection_changed` tell native text services about edits made by the application.
- `EntityInputHandler` adds `paste`, `selection_bounds_for_range`, `set_selected_text_range`, `text_length_utf16`, `accepts_text_input` (default `true`), `text_input_configuration`, and `text_input_editable_range`.
- `TextInputConfiguration` carries `autocorrect`, `autocapitalize`, `suggestions`, and `input_action`. `TextInputAction` is how a software keyboard presents its confirm key. The doc says a press is still ordinary input. `Go` does not push a route.
- `InteractiveElement::aria_value` and `aria_placeholder` store strings for assistive technology. `aria_placeholder`'s doc says it is the placeholder reported when a text input is empty. The div does not paint that string. The published `examples/input.rs` still has its own `content` and `placeholder` fields and still paints the placeholder only while `content` is empty.

`on_click` still emits mouse and keyboard clicks. The keyboard path is stricter than 0.2.2: a focused element records Enter or Space on key-down, and the key-up emits `ClickEvent::Keyboard` only when the focus generation is unchanged and no other key event intervened (`src/elements/div.rs:3125`). There is still no `Button` type and no enabled parameter on `on_click`. `Menu::disabled` (`src/platform/app_menu.rs:32`) is the application menu.

`App::open_url` (`src/app.rs:2049`) has the same signature and the same default-browser doc. `back_stack` still does not occur. `MouseButton::Navigate` is still the hardware button.

`accepts_text_input` is the closest method to an enabled flag, and it defaults to true on the entity. It is not a field of a stock control. The stock field, the stock button, the serializable callback, and the back stack are still absent.

## Read and draw candidates

These candidates stay in this note. They were not written into the registry.

| Row | Read candidate | Draw candidate | Loss |
| --- | --- | --- | --- |
| control.edit | `EntityInputHandler` through `ElementInputHandler`, registered by `Window::handle_input` only while the `FocusHandle` is focused | `unsupported` | The handler forwards IME ranges to the entity for one focused frame. The crate has no text-field control with value, hint, and enabled. The input example stores `content` and `placeholder` and paints the placeholder only while `content` is empty. |
| control.action | `StatefulInteractiveElement::on_click`, with `InteractiveElement::on_mouse_down` for the press alone | `unsupported` | There is no `Button` type. `on_click` emits a left-button press-release, and Enter or Space on key-up when the element is focused. The listener is a paint-time closure with no label, role, or enabled flag. |
| navigation.destination | `App::open_url` | `unsupported` | One URL string opens in the platform default browser. `MouseButton::Navigate` is a hardware mouse button. There is no destination stack, bound path, or route-argument value. |

Representable data, without a stock control: a string the entity stores and paints (the example's `content`), a hint string the entity paints while that value is empty (the example's `placeholder`), and a local closure or `actions!` binding. Unavailable as declarative stock API: the control widget, a serializable callback identity, an enabled field on the 0.2.2 handler or click listener, and a back stack.

## Negative controls

Not run. A later measurement on Apple silicon can use them. They are discriminators, not pixel scores from this note.

1. Edit value versus stock chrome. An entity whose `text_for_range` returns `alpha`, while the element paints no glyphs, must not show `alpha`. If a capture shows those glyphs, the unsupported-field claim is false.
2. Hint versus value. With the example's rule, empty `content` and placeholder `hint` paints `hint`. Non-empty `content` with a different placeholder paints `content` only. A stock hint that stayed visible beside a filled value would fail this pair. In 0.3.14, changing only `aria_placeholder` must not change painted glyphs. It may change the accessibility placeholder.
3. Focus gate. Call `handle_input` with a `FocusHandle` that `is_focused` rejects. The frame's handler list must not gain that handler. A later key or marked-text event must not call that entity. Registering `ElementInputHandler` during paint is not enough.
4. Enabled versus IME flag. `ignore_disabled_input` true and false are arguments of `selected_text_range`. They must not change a painted enabled chrome, because no such chrome is in the API. In 0.3.14, `accepts_text_input` returning false is a separate case from omitting `on_click`. A control that only drops the click listener and leaves `accepts_text_input` at its default still accepts text queries.
5. Mouse press versus activation. `on_mouse_down` without `on_click` must run on the press and must not emit `ClickEvent::Keyboard`. `on_click` on an unfocused element must still emit `ClickEvent::Mouse` after a left press and release inside the hitbox, and must not emit the keyboard click. `on_click` on a focused element must emit `ClickEvent::Keyboard` for unmodified Enter and Space key-up. Shift-Enter must not. In 0.3.14 the key-up must also match the key-down focus generation.
6. Label and enabled are not parameters. A click listener with no text child must not grow button chrome. `Menu::disabled` and the `disabled` color in `colors.rs` must not be scored as the button's enabled flag.
7. Browser URL versus stack. `App::open_url` with one URL must leave the element tree unchanged and must not create an entry that a later pop can remove. Two painted destination strings visible together are labels. A local action that swaps the rendered entity without calling `open_url` must not open the platform browser.
8. Hardware navigate versus route. A `MouseButton::Navigate(Back)` event must not pop an in-app destination, because no stack API exists. `TextInputAction::Go` in 0.3.14 must not change the element tree. `open_url` has no second argument for route parameters.

## Permalinks

gpui 0.2.2, publish commit `69e2130295c2649963eb639fc70b4f2ee8ea1624`:

- [crates.io version](https://crates.io/api/v1/crates/gpui/0.2.2)
- [crate download](https://static.crates.io/crates/gpui/gpui-0.2.2.crate)
- [docs.rs crate](https://docs.rs/crate/gpui/0.2.2)
- [ElementInputHandler docs](https://docs.rs/gpui/0.2.2/gpui/struct.ElementInputHandler.html)
- [InputHandler docs](https://docs.rs/gpui/0.2.2/gpui/trait.InputHandler.html)
- [InteractiveElement docs](https://docs.rs/gpui/0.2.2/gpui/trait.InteractiveElement.html)
- [App docs](https://docs.rs/gpui/0.2.2/gpui/struct.App.html)
- [Window docs](https://docs.rs/gpui/0.2.2/gpui/struct.Window.html)
- [EntityInputHandler and ElementInputHandler](https://github.com/zed-industries/zed/blob/69e2130295c2649963eb639fc70b4f2ee8ea1624/crates/gpui/src/input.rs#L10)
- [Window::handle_input](https://github.com/zed-industries/zed/blob/69e2130295c2649963eb639fc70b4f2ee8ea1624/crates/gpui/src/window.rs#L3400)
- [InteractiveElement](https://github.com/zed-industries/zed/blob/69e2130295c2649963eb639fc70b4f2ee8ea1624/crates/gpui/src/elements/div.rs#L596)
- [StatefulInteractiveElement::on_click](https://github.com/zed-industries/zed/blob/69e2130295c2649963eb639fc70b4f2ee8ea1624/crates/gpui/src/elements/div.rs#L1041)
- [keyboard click](https://github.com/zed-industries/zed/blob/69e2130295c2649963eb639fc70b4f2ee8ea1624/crates/gpui/src/elements/div.rs#L2179)
- [App::open_url](https://github.com/zed-industries/zed/blob/69e2130295c2649963eb639fc70b4f2ee8ea1624/crates/gpui/src/app.rs#L1078)
- [MouseButton::Navigate](https://github.com/zed-industries/zed/blob/69e2130295c2649963eb639fc70b4f2ee8ea1624/crates/gpui/src/interactive.rs#L295)
- [input example](https://github.com/zed-industries/zed/blob/69e2130295c2649963eb639fc70b4f2ee8ea1624/crates/gpui/examples/input.rs#L33)

gpui-pre 0.3.14. Library lines below are the Zed revision whose `input.rs`, `window.rs`, `div.rs`, and `app.rs` match the published crate. The package manifest does not match that path, because the published name is `gpui-pre`.

- [crates.io version](https://crates.io/api/v1/crates/gpui-pre/0.3.14)
- [crate download](https://static.crates.io/crates/gpui-pre/gpui-pre-0.3.14.crate)
- [docs.rs crate](https://docs.rs/crate/gpui-pre/0.3.14)
- [published Cargo.toml](https://docs.rs/crate/gpui-pre/0.3.14/source/Cargo.toml)
- [ElementInputHandler docs](https://docs.rs/gpui-pre/0.3.14/gpui/struct.ElementInputHandler.html)
- [InputHandler docs](https://docs.rs/gpui-pre/0.3.14/gpui/trait.InputHandler.html)
- [InteractiveElement docs](https://docs.rs/gpui-pre/0.3.14/gpui/trait.InteractiveElement.html)
- [Window::handle_input at zed-rev](https://github.com/zed-industries/zed/blob/f126950f9d3b62666f97437ae5d4ccac2272c4db/crates/gpui/src/window.rs#L5885)
- [EntityInputHandler at zed-rev](https://github.com/zed-industries/zed/blob/f126950f9d3b62666f97437ae5d4ccac2272c4db/crates/gpui/src/input.rs#L26)
- [aria_placeholder at zed-rev](https://github.com/zed-industries/zed/blob/f126950f9d3b62666f97437ae5d4ccac2272c4db/crates/gpui/src/elements/div.rs#L1478)
- [keyboard click generation at zed-rev](https://github.com/zed-industries/zed/blob/f126950f9d3b62666f97437ae5d4ccac2272c4db/crates/gpui/src/elements/div.rs#L3125)
- [App::open_url at zed-rev](https://github.com/zed-industries/zed/blob/f126950f9d3b62666f97437ae5d4ccac2272c4db/crates/gpui/src/app.rs#L2049)

Docs.rs pages for both packages returned HTTP 200, including the five type pages and the crate source pages for `Cargo.toml`.
