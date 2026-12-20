# Shadow host boundary controls

Public fixture `fixtures/shadow-host-boundaries`. The viewer's browserless execution replaced the static fallback at both viewports; recordings start at the static fallback and end after the executed card is unverified with `shadow-root-unresolved`.

| Viewport | Placeholders | Exact light child | Closed/scoped light children | Closed content |
| --- | ---: | --- | --- | --- |
| 1440×920 | 4 | rendered | not credited | absent |
| 390×844 | 4 | rendered | not credited | absent |

The exact default-slot control keeps its light child in assignment order. Named-slot, nested, scoped and closed hosts render placeholders instead of crediting light children. The closed root stays `omitted` with cause `closed`; its text never appears in the card or the executed model. Scoped sheet evidence records the tree-owned `style` sheet before the adopted `:host` sheet. The empty live-region proof renders no light children and no placeholder.
