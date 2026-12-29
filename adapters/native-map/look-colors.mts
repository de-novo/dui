// Compares a look table with the one Rust builds, and records it with `--write`.
import { androidLook } from "./rust.mts";
androidLook("cli", process.argv);
