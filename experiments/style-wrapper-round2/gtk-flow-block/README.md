# GTK vertical block flow

| Question | Fixture and cause |
|---|---|
| Can the registry reproduce a vertical box? | The source is a GTK Builder document with two named children. The probe reads their order and the box spacing from the instantiated GtkBox. The registry extracts `flow.block` and lowers it to `box-allocate`. A new box consumes those fields. |
| Does the result depend on spacing and margins? | The first child is 12 logical pixels tall and has a 7px bottom margin. The second has a 9px top margin. With 6px box spacing, additive margins put the second child at y=34. Treating the two margins as one would put it at y=27. |
| Can the comparison detect a placement error? | One control sets only box spacing to zero. Another clears only the second child's top margin. The scorer checks the measured rectangles and every decoded device pixel against the corresponding red, blue and white regions. |

The target instantiates fresh child widgets from the same asset as the source. Their intrinsic sizes, colors and margins are fixture inputs. The registry carries child IDs and spacing. This fixture tests the parent allocation and does not establish cross-platform translation of child margins or equivalence with CSS margin collapse.

## Observed allocations and pixels

At 390×844 and 1440×920, the source, lowered target and repeat had identical full-frame PNG hashes at each scale. The second child started at y=34 logical pixels in all four cases. The gap after the first child was 22px (7px bottom margin + 6px spacing + 9px top margin).

| Single change | Second child y | Changed device pixels at scale 1 | Changed device pixels at scale 2 |
|---|---:|---:|---:|
| Remove 6px box spacing | 28 | 288 | 1152 |
| Remove 9px top margin | 25 | 432 | 1728 |

The width of the moving child was 24px. The two non-overlapping strips left and gained by a 6px vertical shift each contain 144 logical pixels. These counts were measured by comparing decoded frames. The full-frame expected-color check independently covered 20 frames. [Report and per-frame hashes](evidence/report.json).

Boat Linux 6.8.0-117-generic x86_64, Node 24.22.1, Ubuntu 26.10 GTK package `4.24.1+ds-1`, X11/Xvfb and GSK Cairo. The runtime GTK library SHA-256 was `dd01ee061b274caa659081705743720ae8df6d3f9e513534227fe6058999de81`. The runtime fell back to the C locale. An exploratory 4.14.5 capture was excluded. Independent local rescoring reproduced the Boat report hash `3c5af1c488cfe6f961d09428ea66e0f52f0ca56ef1024caaeb7946c59451ca60`.

The small VM `bx_b2433yv3` resumed with `--no-env --ttl 1800`, zero next-start price and 294.41 included hours remaining. The measured command was `cmd_ssjilxffntlb`. After stop `stop_fb2786520d07dcfe`, the sandbox reported stopped, inbound boat-only, no public URL and a completed snapshot verified at 2026-11-30T02:12:57.859Z.

## Reproduction

The Ubuntu packages are installed in a disposable root under the chosen work directory. On the Linux host the work directory contains a `repo` checkout with this experiment, the platform registry, the sibling grid capture helper and the PNG decoder. Run the following on an authorized render machine. Each Xvfb process runs inside the isolated root.

```sh
probe=experiments/style-wrapper-round2/gtk-flow-block
sudo -n unshare --mount --propagation private sh "$work/repo/$probe/runtime.sh" "$work"
sh "$work/repo/$probe/run.sh" "$work"
```

The two capture phases use separate processes. The first writes native source operations. Node lowers them on the host before the GTK target process reads them. To rescore the archived frames, run `node score.mjs evidence` from this experiment directory.
