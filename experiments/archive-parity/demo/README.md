# Archive card parity on dui.sh/demo

**The production source model of the viewer did not reproduce the published demo at either width.** The shipped viewer reads a run index and graph at startup. Its mobile route displays archived thumbnails and its desktop map uses React Flow. A model of the viewer’s TSX alone lacked the selected run, graph, locale and layout results. Recovering classes and input records improved the desktop image, but mobile continued to exceed the 1% threshold.

All cells below use **one fixed initial public reference per width**. Percentages count full-viewport pixels whose largest RGB channel difference exceeds 20. The first five rows use no PNG application content. The last two are a separate control with public record data and packaged images.

| Input to the production card renderer | 390×844 | 1440×920 |
|---|---:|---:|
| Stock release map of the viewer entry | 14.522% | 4.040% |
| Production model with explicit built CSS / viewport | 14.504% | 3.635% |
| Built CSS + public run metadata and explicit viewer state | 14.731% | 3.726% |
| Above + source-derived local prop alias resolution | 16.336% | 4.072% |
| Above + source class and stylesheet sidecar | 16.554% | 2.802% |
| Separate control: per-item derived fields and 40/44 available declared thumbnail files | 14.856% | 2.802% |
| Same control with refreshed graph, explicit deck widths and 44/44 available files | 14.678% | 2.802% |

The explicit CSS model used the same TypeScript source with the primary CSS bundle from its production Vite build. The source experiment resolved both renamed destructured properties of MapView; the stock extractor calls the entire invocation an unsupported component prop. Replacing one placeholder with a v1 instance increased the mounted mobile elements from 37 to 436. Removing the inert click callback alone left the original placeholder in place. The class sidecar recovered JSX class literals and the recognized fixed or conditional portions of expressions. It reapplied the compiled CSS in the existing shadow root and retained explicit inline styles. Neither this fixture-bound cascade nor the prop repair establishes general third-party component support.

The optional control binds 21 distinct opaque list expressions to fields derived from each published graph record, including width, labels, status counts, outgoing links and a content-addressed asset. All 44 declared public thumbnail files were downloadable from the refreshed graph. The mobile card produced 22 image elements, and both images intersecting its viewport decoded successfully. The desktop card produced zero image elements. These files are the demo application's own declared data; no reference-page screenshot entered the candidate. This control is specific to the compiled deck template and has no production extractor or schema changes.

**Reference variability.** The initial public graph's SHA-256 was f849bca0a476d80dfd4aa09be674ce007dffe338f70564b58612cbbe6851de41. Four declared PNG names returned 404, including both dashboard widths. Re-fetching with a cache-busting query returned graph hash 6b631d887b394b19e7893d199c44620917451371108afee504fbf136b93ce148. The refreshed dashboard filename matched the independent reference card's requested asset. The run index hash remained 6d75a466274a05ead2320955bccf80a4df6f3567a11c649f51518b87f90916e3. Reference-to-reference pixel differences reached 5,856/329,160 (1.779%) and 12,474/1,324,800 (0.942%). Against the reference obtained in the same final capture, the packaged control scored 13.184% and 2.741%. Small deltas between public captures are therefore inconclusive.

**Remaining limits.** Desktop has no corresponding source-model layout of the React Flow viewport or its runtime graph coordinates. The mobile model still loses parts of per-item logic and external component rendering, including icon geometry, audit/selection state and nested styles. With the complete thumbnail control the renderer reported 510 unresolved facts on mobile and 243 on desktop. The width-aware built-CSS, alias, state and sidecar controls are explicit research inputs. The previous homepage Taffy controls remain a separate static HTML experiment.

The release CLI and renderer use [dui 0234313](https://github.com/de-novo/dui/commit/0234313be1325619abf88a34d38d9b38507963cc). The entry is apps/canvas/src/preview.tsx and the selected component is src/preview.tsx#Viewer. The stock model SHA-256 is 93e748f4dab1788f966ac01f566306eebf0f67f643b112cfbe477b78a3591556. Chrome 151.0.7922.108 performed candidate card rasterization and independent public-page verification on Boat Linux x86_64, Node 24.22.1, DPR 1, English, light mode and no scroll. No observed styles, rectangles or user DOM were rendered into the candidate.

[Source-only controls and raw counts](results.json) · [Packaged control raw counts](packaged/results.json) · [Matched fresh reference](matched-fresh.json) · [Reference drift](reference-drift.json) · [390px comparison](packaged/comparison-390.png) · [1440px comparison](packaged/comparison-1440.png) · [Reproduction](../reproduce.md)
