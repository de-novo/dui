# Declaration-level diff for issue 556

Generated with the product-path models and `model_diff.py` from the real-screen harness. Keys are `(node id, property, when)`. `onlyBefore` rows are mostly unresolved placeholders that disappear when a cascade winner is proven; `onlyAfter` rows are conditional or theme alternatives exposed once that winner exists. They are key-presence categories, not lost or invented resolved values by themselves.

## Category counts

| Screen | Compared heads | newlyResolved | newlyUnresolved | changed | onlyBefore | onlyAfter |
|---|---|---:|---:|---:|---:|---:|
| Obora `LoginPage` | main -> corrected | 10 | 0 | 0 | 36 | 0 |
| Obora `LoginPage` | old PR head -> corrected | 0 | 2 | 0 | 0 | 26 |
| demo `Viewer` | main -> corrected | 46 | 0 | 12 | 14 | 77 |
| demo `Viewer` | old PR head -> corrected | 0 | 260 | 0 | 69 | 523 |

## Every changed resolved value

All twelve changed rows are in the demo viewer, on the two `select` nodes under `<aside className="inspector glass-panel">` in `src/features/inspector/ScreenInspector.tsx`. The positive `.inspector select` ancestor match is entirely inside that component and has higher specificity than the element rule `select`, so the correction is `var(--card)`/`#202020` to `var(--glass-surface)`/`#ffffff14` for background and `var(--border)`/`#444444` to `var(--glass-line)`/`#ffffff26` for the border-color longhands in the dark scheme. No already-resolved value becomes unresolved in the main-to-corrected diff.

### Obora `LoginPage` (0)


### demo `Viewer` (12)

| Node | Property | when | main | corrected | declaration |
|---|---|---|---|---|---|
| `src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.7.0.0.1` | `background` | `{"colorScheme": "dark"}` | `{"kind":"color","value":"#202020"}` | `{"kind":"color","value":"#ffffff14"}` | `background:var(--glass-surface);` |
| `src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.7.0.0.1` | `borderBottomColor` | `{"colorScheme": "dark"}` | `{"kind":"color","value":"#444444"}` | `{"kind":"color","value":"#ffffff26"}` | `border-color:var(--glass-line);` |
| `src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.7.0.0.1` | `borderColor` | `{"colorScheme": "dark"}` | `{"kind":"color","value":"#444444"}` | `{"kind":"color","value":"#ffffff26"}` | `border-color:var(--glass-line);` |
| `src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.7.0.0.1` | `borderLeftColor` | `{"colorScheme": "dark"}` | `{"kind":"color","value":"#444444"}` | `{"kind":"color","value":"#ffffff26"}` | `border-color:var(--glass-line);` |
| `src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.7.0.0.1` | `borderRightColor` | `{"colorScheme": "dark"}` | `{"kind":"color","value":"#444444"}` | `{"kind":"color","value":"#ffffff26"}` | `border-color:var(--glass-line);` |
| `src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.7.0.0.1` | `borderTopColor` | `{"colorScheme": "dark"}` | `{"kind":"color","value":"#444444"}` | `{"kind":"color","value":"#ffffff26"}` | `border-color:var(--glass-line);` |
| `src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.8.0.0.1` | `background` | `{"colorScheme": "dark"}` | `{"kind":"color","value":"#202020"}` | `{"kind":"color","value":"#ffffff14"}` | `background:var(--glass-surface);` |
| `src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.8.0.0.1` | `borderBottomColor` | `{"colorScheme": "dark"}` | `{"kind":"color","value":"#444444"}` | `{"kind":"color","value":"#ffffff26"}` | `border-color:var(--glass-line);` |
| `src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.8.0.0.1` | `borderColor` | `{"colorScheme": "dark"}` | `{"kind":"color","value":"#444444"}` | `{"kind":"color","value":"#ffffff26"}` | `border-color:var(--glass-line);` |
| `src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.8.0.0.1` | `borderLeftColor` | `{"colorScheme": "dark"}` | `{"kind":"color","value":"#444444"}` | `{"kind":"color","value":"#ffffff26"}` | `border-color:var(--glass-line);` |
| `src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.8.0.0.1` | `borderRightColor` | `{"colorScheme": "dark"}` | `{"kind":"color","value":"#444444"}` | `{"kind":"color","value":"#ffffff26"}` | `border-color:var(--glass-line);` |
| `src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.8.0.0.1` | `borderTopColor` | `{"colorScheme": "dark"}` | `{"kind":"color","value":"#444444"}` | `{"kind":"color","value":"#ffffff26"}` | `border-color:var(--glass-line);` |

## Exact harness output (`main -> corrected`, `--list 20`)

### Obora `LoginPage`

```text
{'newlyResolved': 10, 'newlyUnresolved': 0, 'changed': 0, 'onlyBefore': 36, 'onlyAfter': 0}
  newlyResolved: packages/ui/src/command.tsx#CommandInput@0.0 width when=null :: {'kind': 'unresolved', 'text': 'width:100%', 'reason': 'Cannot prove the winning built CSS cascade', 'refinement': {'kind': 'length', 'value': 1, 'unit': 'px'}} -> {'kind': 'length', 'value': 1, 'unit': 'px'} [width:1px;]
  newlyResolved: packages/ui/src/panel.tsx#Panel@0.0.0.0.0.0.0 shrink when=null :: {'kind': 'unresolved', 'text': 'flex-shrink:0', 'reason': 'Cannot prove the winning built CSS cascade', 'refinement': {'kind': 'number', 'value': 1}} -> {'kind': 'number', 'value': 1} [flex-shrink:1]
  newlyResolved: packages/ui/src/panel.tsx#Panel@0.0.0.0.2 shrink when=null :: {'kind': 'unresolved', 'text': 'flex-shrink:0', 'reason': 'Cannot prove the winning built CSS cascade', 'refinement': {'kind': 'number', 'value': 0}} -> {'kind': 'number', 'value': 0} [flex-shrink:0]
  newlyResolved: packages/ui/src/shell.tsx#TabReveal@0.0 width when=null :: {'kind': 'unresolved', 'text': 'width:100%', 'reason': 'Cannot prove the winning built CSS cascade', 'refinement': {'kind': 'length', 'value': 2.5, 'unit': 'rem'}} -> {'kind': 'length', 'value': 2.5, 'unit': 'rem'} [width:calc(var(--spacing) * 10)]
  newlyResolved: packages/ui/src/skeleton.tsx#Skeleton@0 borderBottomLeftRadius when=null :: {'kind': 'unresolved', 'text': 'border-radius:var(--radius-card)', 'reason': 'Cannot prove the winning built CSS cascade', 'refinement': {'kind': 'length', 'value': 8, 'unit': 'px'}} -> {'kind': 'length', 'value': 8, 'unit': 'px'} [border-radius:var(--radius-card)]
  newlyResolved: packages/ui/src/skeleton.tsx#Skeleton@0 borderBottomRightRadius when=null :: {'kind': 'unresolved', 'text': 'border-radius:var(--radius-card)', 'reason': 'Cannot prove the winning built CSS cascade', 'refinement': {'kind': 'length', 'value': 8, 'unit': 'px'}} -> {'kind': 'length', 'value': 8, 'unit': 'px'} [border-radius:var(--radius-card)]
  newlyResolved: packages/ui/src/skeleton.tsx#Skeleton@0 borderRadius when=null :: {'kind': 'unresolved', 'text': 'border-radius:var(--radius-card)', 'reason': 'Cannot prove the winning built CSS cascade', 'refinement': {'kind': 'length', 'value': 8, 'unit': 'px'}} -> {'kind': 'length', 'value': 8, 'unit': 'px'} [border-radius:var(--radius-card)]
  newlyResolved: packages/ui/src/skeleton.tsx#Skeleton@0 borderTopLeftRadius when=null :: {'kind': 'unresolved', 'text': 'border-radius:var(--radius-card)', 'reason': 'Cannot prove the winning built CSS cascade', 'refinement': {'kind': 'length', 'value': 8, 'unit': 'px'}} -> {'kind': 'length', 'value': 8, 'unit': 'px'} [border-radius:var(--radius-card)]
  newlyResolved: packages/ui/src/skeleton.tsx#Skeleton@0 borderTopRightRadius when=null :: {'kind': 'unresolved', 'text': 'border-radius:var(--radius-card)', 'reason': 'Cannot prove the winning built CSS cascade', 'refinement': {'kind': 'length', 'value': 8, 'unit': 'px'}} -> {'kind': 'length', 'value': 8, 'unit': 'px'} [border-radius:var(--radius-card)]
  newlyResolved: src/routes/login.tsx#LoginCard@0.0 width when=null :: {'kind': 'unresolved', 'text': 'width:100%', 'reason': 'Cannot prove the winning built CSS cascade', 'refinement': {'kind': 'length', 'value': 100, 'unit': 'percent'}} -> {'kind': 'length', 'value': 100, 'unit': 'percent'} [width:100%]
```

### demo `Viewer`

```text
{'newlyResolved': 46, 'newlyUnresolved': 0, 'changed': 12, 'onlyBefore': 14, 'onlyAfter': 77}
  changed: src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.7.0.0.1 background when={"colorScheme": "dark"} :: {'kind': 'color', 'value': '#202020'} -> {'kind': 'color', 'value': '#ffffff14'} [background:var(--glass-surface);]
  changed: src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.7.0.0.1 borderBottomColor when={"colorScheme": "dark"} :: {'kind': 'color', 'value': '#444444'} -> {'kind': 'color', 'value': '#ffffff26'} [border-color:var(--glass-line);]
  changed: src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.7.0.0.1 borderColor when={"colorScheme": "dark"} :: {'kind': 'color', 'value': '#444444'} -> {'kind': 'color', 'value': '#ffffff26'} [border-color:var(--glass-line);]
  changed: src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.7.0.0.1 borderLeftColor when={"colorScheme": "dark"} :: {'kind': 'color', 'value': '#444444'} -> {'kind': 'color', 'value': '#ffffff26'} [border-color:var(--glass-line);]
  changed: src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.7.0.0.1 borderRightColor when={"colorScheme": "dark"} :: {'kind': 'color', 'value': '#444444'} -> {'kind': 'color', 'value': '#ffffff26'} [border-color:var(--glass-line);]
  changed: src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.7.0.0.1 borderTopColor when={"colorScheme": "dark"} :: {'kind': 'color', 'value': '#444444'} -> {'kind': 'color', 'value': '#ffffff26'} [border-color:var(--glass-line);]
  changed: src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.8.0.0.1 background when={"colorScheme": "dark"} :: {'kind': 'color', 'value': '#202020'} -> {'kind': 'color', 'value': '#ffffff14'} [background:var(--glass-surface);]
  changed: src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.8.0.0.1 borderBottomColor when={"colorScheme": "dark"} :: {'kind': 'color', 'value': '#444444'} -> {'kind': 'color', 'value': '#ffffff26'} [border-color:var(--glass-line);]
  changed: src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.8.0.0.1 borderColor when={"colorScheme": "dark"} :: {'kind': 'color', 'value': '#444444'} -> {'kind': 'color', 'value': '#ffffff26'} [border-color:var(--glass-line);]
  changed: src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.8.0.0.1 borderLeftColor when={"colorScheme": "dark"} :: {'kind': 'color', 'value': '#444444'} -> {'kind': 'color', 'value': '#ffffff26'} [border-color:var(--glass-line);]
  changed: src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.8.0.0.1 borderRightColor when={"colorScheme": "dark"} :: {'kind': 'color', 'value': '#444444'} -> {'kind': 'color', 'value': '#ffffff26'} [border-color:var(--glass-line);]
  changed: src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.8.0.0.1 borderTopColor when={"colorScheme": "dark"} :: {'kind': 'color', 'value': '#444444'} -> {'kind': 'color', 'value': '#ffffff26'} [border-color:var(--glass-line);]
  newlyResolved: src/components/ui/button.tsx#Button@0.1.0 opacity when=null :: {'kind': 'unresolved', 'text': 'opacity:.08!important', 'reason': 'Cannot prove the winning built CSS cascade', 'refinement': {'kind': 'number', 'value': 1}} -> {'kind': 'number', 'value': 1} [opacity:1;]
  newlyResolved: src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.6.0.0.1.0.0.0 columnGap when=null :: {'kind': 'unresolved', 'text': 'gap:4px;', 'reason': 'Cannot prove the winning built CSS cascade'} -> {'kind': 'length', 'value': 4, 'unit': 'px'} [gap:4px;]
  newlyResolved: src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.6.0.0.1.0.0.0 display when=null :: {'kind': 'unresolved', 'text': 'display:grid', 'reason': 'Cannot prove the winning built CSS cascade'} -> {'kind': 'keyword', 'value': 'grid'} [display:grid]
  newlyResolved: src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.6.0.0.1.0.0.0 gap when=null :: {'kind': 'unresolved', 'text': 'gap:4px;', 'reason': 'Cannot prove the winning built CSS cascade'} -> {'kind': 'length', 'value': 4, 'unit': 'px'} [gap:4px;]
  newlyResolved: src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.6.0.0.1.0.0.0 marginBottom when=null :: {'kind': 'unresolved', 'text': 'margin:0;', 'reason': 'Cannot prove the winning built CSS cascade', 'refinement': {'kind': 'length', 'value': 0, 'unit': 'px'}} -> {'kind': 'length', 'value': 0, 'unit': 'px'} [margin:0;]
  newlyResolved: src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.6.0.0.1.0.0.0 marginEnd when=null :: {'kind': 'unresolved', 'text': 'margin:0;', 'reason': 'Cannot prove the winning built CSS cascade', 'refinement': {'kind': 'length', 'value': 0, 'unit': 'px'}} -> {'kind': 'length', 'value': 0, 'unit': 'px'} [margin:0;]
  newlyResolved: src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.6.0.0.1.0.0.0 marginStart when=null :: {'kind': 'unresolved', 'text': 'margin:0;', 'reason': 'Cannot prove the winning built CSS cascade', 'refinement': {'kind': 'length', 'value': 0, 'unit': 'px'}} -> {'kind': 'length', 'value': 0, 'unit': 'px'} [margin:0;]
  newlyResolved: src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.6.0.0.1.0.0.0 marginTop when=null :: {'kind': 'unresolved', 'text': 'margin:0;', 'reason': 'Cannot prove the winning built CSS cascade', 'refinement': {'kind': 'length', 'value': 0, 'unit': 'px'}} -> {'kind': 'length', 'value': 0, 'unit': 'px'} [margin:0;]
  newlyResolved: src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.6.0.0.1.0.0.0 rowGap when=null :: {'kind': 'unresolved', 'text': 'gap:4px;', 'reason': 'Cannot prove the winning built CSS cascade'} -> {'kind': 'length', 'value': 4, 'unit': 'px'} [gap:4px;]
  newlyResolved: src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.6.0.0.1.0.0.0.0 fontSize when=null :: {'kind': 'unresolved', 'text': 'font-size:11px', 'reason': 'Cannot prove the winning built CSS cascade'} -> {'kind': 'length', 'value': 11, 'unit': 'px'} [font-size:11px]
  newlyResolved: src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.6.0.0.1.0.0.0.1 borderBottomLeftRadius when=null :: {'kind': 'unresolved', 'text': 'border-radius:6px;', 'reason': 'Cannot prove the winning built CSS cascade'} -> {'kind': 'length', 'value': 6, 'unit': 'px'} [border-radius:6px;]
  newlyResolved: src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.6.0.0.1.0.0.0.1 borderBottomRightRadius when=null :: {'kind': 'unresolved', 'text': 'border-radius:6px;', 'reason': 'Cannot prove the winning built CSS cascade'} -> {'kind': 'length', 'value': 6, 'unit': 'px'} [border-radius:6px;]
  newlyResolved: src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.6.0.0.1.0.0.0.1 borderRadius when=null :: {'kind': 'unresolved', 'text': 'border-radius:6px;', 'reason': 'Cannot prove the winning built CSS cascade'} -> {'kind': 'length', 'value': 6, 'unit': 'px'} [border-radius:6px;]
  newlyResolved: src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.6.0.0.1.0.0.0.1 borderTopLeftRadius when=null :: {'kind': 'unresolved', 'text': 'border-radius:6px;', 'reason': 'Cannot prove the winning built CSS cascade'} -> {'kind': 'length', 'value': 6, 'unit': 'px'} [border-radius:6px;]
  newlyResolved: src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.6.0.0.1.0.0.0.1 borderTopRightRadius when=null :: {'kind': 'unresolved', 'text': 'border-radius:6px;', 'reason': 'Cannot prove the winning built CSS cascade'} -> {'kind': 'length', 'value': 6, 'unit': 'px'} [border-radius:6px;]
  newlyResolved: src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.6.0.0.1.1.0.0 columnGap when=null :: {'kind': 'unresolved', 'text': 'gap:4px;', 'reason': 'Cannot prove the winning built CSS cascade'} -> {'kind': 'length', 'value': 4, 'unit': 'px'} [gap:4px;]
  newlyResolved: src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.6.0.0.1.1.0.0 display when=null :: {'kind': 'unresolved', 'text': 'display:grid', 'reason': 'Cannot prove the winning built CSS cascade'} -> {'kind': 'keyword', 'value': 'grid'} [display:grid]
  newlyResolved: src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.6.0.0.1.1.0.0 gap when=null :: {'kind': 'unresolved', 'text': 'gap:4px;', 'reason': 'Cannot prove the winning built CSS cascade'} -> {'kind': 'length', 'value': 4, 'unit': 'px'} [gap:4px;]
  newlyResolved: src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.6.0.0.1.1.0.0 marginBottom when=null :: {'kind': 'unresolved', 'text': 'margin:0;', 'reason': 'Cannot prove the winning built CSS cascade', 'refinement': {'kind': 'length', 'value': 0, 'unit': 'px'}} -> {'kind': 'length', 'value': 0, 'unit': 'px'} [margin:0;]
  newlyResolved: src/features/inspector/ScreenInspector.tsx#ScreenInspector@0.6.0.0.1.1.0.0 marginEnd when=null :: {'kind': 'unresolved', 'text': 'margin:0;', 'reason': 'Cannot prove the winning built CSS cascade', 'refinement': {'kind': 'length', 'value': 0, 'unit': 'px'}} -> {'kind': 'length', 'value': 0, 'unit': 'px'} [margin:0;]
```

## Exact harness output (`old PR head -> corrected`, `--list 20`)

### Obora `LoginPage`

```text
{'newlyResolved': 0, 'newlyUnresolved': 2, 'changed': 0, 'onlyBefore': 0, 'onlyAfter': 26}
  newlyUnresolved: packages/ui/src/shell.tsx#TabReveal@0 shrink when=null :: {'kind': 'number', 'value': 0} -> {'kind': 'unresolved', 'text': 'flex-shrink:0', 'reason': 'Cannot prove the winning built CSS cascade', 'refinement': {'kind': 'number', 'value': 0}} [flex-shrink:0]
  newlyUnresolved: packages/ui/src/shell.tsx#TabReveal@0 width when=null :: {'kind': 'length', 'value': 100, 'unit': 'percent'} -> {'kind': 'unresolved', 'text': 'width:100%', 'reason': 'Cannot prove the winning built CSS cascade', 'refinement': {'kind': 'length', 'value': 100, 'unit': 'percent'}} [width:100%]
```

### demo `Viewer`

```text
{'newlyResolved': 0, 'newlyUnresolved': 260, 'changed': 0, 'onlyBefore': 69, 'onlyAfter': 523}
  newlyUnresolved: src/components/NativeSourceEvidence.tsx#DiscoveryLimitations@0.final.1.0.0 borderLeftStyle when=null :: {'kind': 'keyword', 'value': 'solid'} -> {'kind': 'unresolved', 'text': 'border-left:3px solid #ef803f;', 'reason': 'Cannot prove the winning built CSS cascade', 'refinement': {'kind': 'keyword', 'value': 'solid'}} [border-left:3px solid #ef803f;]
  newlyUnresolved: src/components/NativeSourceEvidence.tsx#DiscoveryLimitations@0.final.1.0.0 borderLeftWidth when=null :: {'kind': 'length', 'value': 0, 'unit': 'px'} -> {'kind': 'unresolved', 'text': 'border-left:3px solid #ef803f;', 'reason': 'Cannot prove the winning built CSS cascade', 'refinement': {'kind': 'length', 'value': 0, 'unit': 'px'}} [border-left:3px solid #ef803f;]
  newlyUnresolved: src/components/NativeSourceEvidence.tsx#DiscoveryLimitations@0.final.1.0.0 borderStyle when=null :: {'kind': 'keyword', 'value': 'solid'} -> {'kind': 'unresolved', 'text': 'border-left:3px solid #ef803f;', 'reason': 'Cannot prove the winning built CSS cascade', 'refinement': {'kind': 'keyword', 'value': 'solid'}} [border-left:3px solid #ef803f;]
  newlyUnresolved: src/components/NativeSourceEvidence.tsx#DiscoveryLimitations@0.final.1.0.0 borderWidth when=null :: {'kind': 'length', 'value': 0, 'unit': 'px'} -> {'kind': 'unresolved', 'text': 'border-left:3px solid #ef803f;', 'reason': 'Cannot prove the winning built CSS cascade', 'refinement': {'kind': 'length', 'value': 0, 'unit': 'px'}} [border-left:3px solid #ef803f;]
  newlyUnresolved: src/components/NativeSourceEvidence.tsx#DiscoveryLimitations@0.final.1.0.0 paddingBottom when=null :: {'kind': 'length', 'value': 0, 'unit': 'px'} -> {'kind': 'unresolved', 'text': 'padding:4px 7px;', 'reason': 'Cannot prove the winning built CSS cascade', 'refinement': {'kind': 'length', 'value': 0, 'unit': 'px'}} [padding:4px 7px;]
  newlyUnresolved: src/components/NativeSourceEvidence.tsx#DiscoveryLimitations@0.final.1.0.0 paddingEnd when=null :: {'kind': 'length', 'value': 0, 'unit': 'px'} -> {'kind': 'unresolved', 'text': 'padding:4px 7px;', 'reason': 'Cannot prove the winning built CSS cascade', 'refinement': {'kind': 'length', 'value': 0, 'unit': 'px'}} [padding:4px 7px;]
  newlyUnresolved: src/components/NativeSourceEvidence.tsx#DiscoveryLimitations@0.final.1.0.0 paddingStart when=null :: {'kind': 'length', 'value': 0, 'unit': 'px'} -> {'kind': 'unresolved', 'text': 'padding:4px 7px;', 'reason': 'Cannot prove the winning built CSS cascade', 'refinement': {'kind': 'length', 'value': 0, 'unit': 'px'}} [padding:4px 7px;]
  newlyUnresolved: src/components/NativeSourceEvidence.tsx#DiscoveryLimitations@0.final.1.0.0 paddingTop when=null :: {'kind': 'length', 'value': 0, 'unit': 'px'} -> {'kind': 'unresolved', 'text': 'padding:4px 7px;', 'reason': 'Cannot prove the winning built CSS cascade', 'refinement': {'kind': 'length', 'value': 0, 'unit': 'px'}} [padding:4px 7px;]
  newlyUnresolved: src/components/NativeSourceEvidence.tsx#NativeSourceEvidence@0.1 fontFamily when=null :: {'kind': 'keyword', 'value': 'ui-monospace, monospace'} -> {'kind': 'unresolved', 'text': 'font-family:var(--font-mono)', 'reason': 'Cannot prove the winning built CSS cascade', 'refinement': {'kind': 'keyword', 'value': 'ui-monospace, monospace'}} [font-family:var(--font-mono)]
  newlyUnresolved: src/components/NativeSourceEvidence.tsx#NativeSourceEvidence@0.1 fontSize when=null :: {'kind': 'length', 'value': 1, 'unit': 'em'} -> {'kind': 'unresolved', 'text': 'font-size:11px', 'reason': 'Cannot prove the winning built CSS cascade', 'refinement': {'kind': 'length', 'value': 1, 'unit': 'em'}} [font-size:11px]
  newlyUnresolved: src/components/NativeSourceEvidence.tsx#NativeSourceEvidence@0.1 paddingBottom when=null :: {'kind': 'length', 'value': 0, 'unit': 'px'} -> {'kind': 'unresolved', 'text': 'padding:2px 6px;', 'reason': 'Cannot prove the winning built CSS cascade', 'refinement': {'kind': 'length', 'value': 0, 'unit': 'px'}} [padding:2px 6px;]
  newlyUnresolved: src/components/NativeSourceEvidence.tsx#NativeSourceEvidence@0.1 paddingEnd when=null :: {'kind': 'length', 'value': 0, 'unit': 'px'} -> {'kind': 'unresolved', 'text': 'padding:2px 6px;', 'reason': 'Cannot prove the winning built CSS cascade', 'refinement': {'kind': 'length', 'value': 0, 'unit': 'px'}} [padding:2px 6px;]
  newlyUnresolved: src/components/NativeSourceEvidence.tsx#NativeSourceEvidence@0.1 paddingStart when=null :: {'kind': 'length', 'value': 0, 'unit': 'px'} -> {'kind': 'unresolved', 'text': 'padding:2px 6px;', 'reason': 'Cannot prove the winning built CSS cascade', 'refinement': {'kind': 'length', 'value': 0, 'unit': 'px'}} [padding:2px 6px;]
  newlyUnresolved: src/components/NativeSourceEvidence.tsx#NativeSourceEvidence@0.1 paddingTop when=null :: {'kind': 'length', 'value': 0, 'unit': 'px'} -> {'kind': 'unresolved', 'text': 'padding:2px 6px;', 'reason': 'Cannot prove the winning built CSS cascade', 'refinement': {'kind': 'length', 'value': 0, 'unit': 'px'}} [padding:2px 6px;]
  newlyUnresolved: src/components/NativeSourceEvidence.tsx#NativeSourceEvidence@0.3.0.0.2 fontFamily when=null :: {'kind': 'keyword', 'value': 'ui-monospace, monospace'} -> {'kind': 'unresolved', 'text': 'font-family:var(--font-mono)', 'reason': 'Cannot prove the winning built CSS cascade', 'refinement': {'kind': 'keyword', 'value': 'ui-monospace, monospace'}} [font-family:var(--font-mono)]
  newlyUnresolved: src/components/NativeSourceEvidence.tsx#NativeSourceEvidence@0.3.0.0.2 fontSize when=null :: {'kind': 'length', 'value': 1, 'unit': 'em'} -> {'kind': 'unresolved', 'text': 'font-size:11px', 'reason': 'Cannot prove the winning built CSS cascade', 'refinement': {'kind': 'length', 'value': 1, 'unit': 'em'}} [font-size:11px]
  newlyUnresolved: src/components/NativeSourceEvidence.tsx#NativeSourceEvidence@0.3.0.0.2 paddingBottom when=null :: {'kind': 'length', 'value': 0, 'unit': 'px'} -> {'kind': 'unresolved', 'text': 'padding:2px 6px;', 'reason': 'Cannot prove the winning built CSS cascade', 'refinement': {'kind': 'length', 'value': 0, 'unit': 'px'}} [padding:2px 6px;]
  newlyUnresolved: src/components/NativeSourceEvidence.tsx#NativeSourceEvidence@0.3.0.0.2 paddingEnd when=null :: {'kind': 'length', 'value': 0, 'unit': 'px'} -> {'kind': 'unresolved', 'text': 'padding:2px 6px;', 'reason': 'Cannot prove the winning built CSS cascade', 'refinement': {'kind': 'length', 'value': 0, 'unit': 'px'}} [padding:2px 6px;]
  newlyUnresolved: src/components/NativeSourceEvidence.tsx#NativeSourceEvidence@0.3.0.0.2 paddingStart when=null :: {'kind': 'length', 'value': 0, 'unit': 'px'} -> {'kind': 'unresolved', 'text': 'padding:2px 6px;', 'reason': 'Cannot prove the winning built CSS cascade', 'refinement': {'kind': 'length', 'value': 0, 'unit': 'px'}} [padding:2px 6px;]
  newlyUnresolved: src/components/NativeSourceEvidence.tsx#NativeSourceEvidence@0.3.0.0.2 paddingTop when=null :: {'kind': 'length', 'value': 0, 'unit': 'px'} -> {'kind': 'unresolved', 'text': 'padding:2px 6px;', 'reason': 'Cannot prove the winning built CSS cascade', 'refinement': {'kind': 'length', 'value': 0, 'unit': 'px'}} [padding:2px 6px;]
```
