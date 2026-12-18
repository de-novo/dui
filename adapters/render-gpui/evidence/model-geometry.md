# Model geometry finding

Finding: the default `dui-render-gpui` path uses `dui-layout` geometry for model nodes; it does not let GPUI's flex layout position those nodes. A legacy GPUI-layout path still exists as an explicit or error fallback and is slice-2 work.

Evidence:

- `src/main.rs:227` makes `shared` the default `--layout-mode`; `src/main.rs:240-246` accepts only `shared` or `legacy`.
- `src/main.rs:146-152` calls `layout_shared` unless legacy was requested. On success `src/main.rs:157-175` stores the shared layout and records mode `shared`.
- `src/shared.rs:478-486` builds a `dui_layout::LayoutInput` from the viewport/environment and calls `dui_layout::layout_model`, with GPUI used only as the text measurer.
- `src/main.rs:276-285` renders the successful path through `render_shared_tree`.
- `src/shared.rs:1253-1265` makes one full-size GPUI canvas and paints the shared box tree inside it. `src/shared.rs:1136-1144` derives each painted rectangle from the `BoxNode`; `src/shared.rs:971-981` derives each text paint origin from the node's coordinates and the fragment baseline. Model nodes are therefore not inserted as a GPUI-laid-out element tree.
- The exception is explicit/fallback behavior: `src/main.rs:178-187` leaves `shared` unset after a shared-layout error, and `src/main.rs:287-291` then calls `render_model_with_bounds`. That legacy function builds a GPUI element tree at `src/lib.rs:4120-4131`, so GPUI layout positions model content in legacy mode. Explicit `--layout-mode legacy` takes the same path.

The wasm viewer added in slice 1 has no legacy fallback: `src/bin/dui-render-gpui-web.rs` calls `layout_shared` and renders only `render_shared_tree`; a shared-layout error is reported through `data-dui-gpui` instead of re-laying out the model.
