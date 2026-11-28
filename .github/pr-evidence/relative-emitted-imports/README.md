# Relative emitted imports

The independent fixture uses two authored files. Map its directory with `dui map .`, open the resulting archive and select the page at 1440×920 or 390×844.

**src/App.tsx**

```tsx
import { Station } from "./frame.js";

export default function Page() {
  return <main><h1>Train departures</h1><Station /></main>;
}
```

**src/frame.tsx**

```tsx
export function Station() {
  return <strong>Platform ready</strong>;
}
```

Each timed save replaces the station label with a unique marker. The observer requires visible text in the selected mounted card, checks element bounds and hit testing, then waits two animation frames. The deadline is five seconds per save. The previous build showed the heading with an unresolved component underneath. The patched resolver reaches the authored station through the explicit emitted filename. No state, API, browser capture or JavaScript module execution is required by the map.

The public fixture supplies all attached images and recordings. The real workspace contributes only aggregate measurements in `results.json`. Its authenticated route uses an explicitly supplied synthetic session in configured runs.
