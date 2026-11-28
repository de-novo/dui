# Full-model costs with the production Rust types

Boat Linux x86_64, release build of dui-core at 0234313, using the four unchanged JSON inputs from the [codec acquisition](../codec/README.md). After confirming that canonical output passes SourceModel::from_json and round-trips to the same Rust value, the probe takes 11 samples after two warm-ups. Times in the table are medians in milliseconds. The compact serializer and typed decoder each operate on bytes in memory. Semantic validation is separately timed on the decoded value. SourceModel::to_json produces pretty, newline-terminated canonical JSON. Timings end before output destruction and exclude file I/O. Each app runs in a fresh process. These whole-model operations are relevant to snapshot load/export, not the normal browser patch.

| Project | Compact encode | Typed decode | Validate | Canonical encode |
|---|---:|---:|---:|---:|
| astro-paper | 9.713 | 37.715 | 20.007 | 32.563 |
| dui-site | 2.422 | 12.114 | 3.175 | 9.668 |
| shadcn-admin | 3.070 | 11.666 | 5.413 | 8.068 |
| shadcn-store | 5.801 | 21.961 | 10.623 | 15.645 |

In a disposable pinned checkout, copy typed.rs to crates/dui-core/examples/typed.rs and run cargo build --locked --release -p dui-core --example typed. Pass each baseline source-model.json path to target/release/examples/typed. Measurements use the existing serde_json and dui-core dependencies. The raw per-iteration samples are in evidence/.
