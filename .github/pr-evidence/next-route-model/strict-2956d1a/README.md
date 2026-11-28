# Next admin mounted-card comparison

Boat Linux, release binary built from 2956d1a7b6b17a7813e6dc5421172b15d3712284. The exact binary SHA-256 and RGB pixel counts are in summary.json. Fresh browserless map of the pinned next-shadcn-admin project; loopback Chrome observers opened the mounted viewer and the upstream Next dev server.

| Viewport | Independent page files | Route cards mounted | Distinctive route content confirmed | Users exact pixels | Users RGB within 2 |
|---|---:|---:|---:|---:|---:|
| 1440×920 | 37 | 36 | 29 | 63.2864% | 67.0257% |
| 390×844 | 37 | 36 | 26 | 60.1328% | 62.8558% |

The inventory walked src/app for page.tsx and removed route groups. It includes redirect entry points. Each width used independent upstream browser text observations. The conservative content gate required the URL to remain on the independently enumerated route and a card to contain a reference text line of at least eight characters found on only that route at that width. This measures identifiable content. It does not certify all widgets or all rows on other routes. The reference text probe covered the first 5,000 characters and the card probe the first 12,000 characters. A missing match can reflect this probe limit, a redirect, shared copy, or missing content. The results for /dashboard/users additionally require the actual table, seven headers, ten initial rows and the first user Olivia Rhye. Both views met that gate.

Chrome put the existing model frame into fullscreen to exclude viewer controls; its original white frame background, exact logical dimensions, untouched shadow markup, unit scale, and absence of overlay children were verified. Only those frame images are used for pixel ratios. The reference is the local upstream dev page, including anything the upstream dev server itself paints. RGB within 2 requires all three channels to differ by at most two. Browser source, structural facts and local mock data remain separate from the candidate pixels.

Desktop [reference](imgs/ref-1440.png) and [card](imgs/card-1440.png). Mobile [reference](imgs/ref-390.png) and [card](imgs/card-390.png). Hot-save recordings and write latency for this same release binary are in the sibling release-2956d1a directory.
