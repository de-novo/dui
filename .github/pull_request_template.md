## Outcome

Closes #<!-- issue number. Use "Refs #" for a part of an issue. Every PR needs one. -->

Link the governing decision and describe the affected runtime path. Identify dependencies and shared files.

Follow the [Rust implementation rule](https://github.com/de-novo/dui/blob/main/docs/en/architecture.md#rust-policy). For any new non-Rust code, identify the host or toolchain requirement, why Rust or WebAssembly cannot meet it and which logic remains in Rust. For migrations, link the parity checks.

If proposing a new [Web dependency](https://github.com/de-novo/dui/blob/main/docs/en/architecture.md#web-dependencies), identify its standardized inputs and outputs and explain why implementing and maintaining it would be exceptionally costly. Link dated evidence of upstream maintenance and compare long-term integration, upgrade and compatibility costs with in-house Rust. Include license, performance, isolation, determinism and resource checks.

## Verification

List commands and results, case IDs, evidence revision and remaining gaps. For a UI change attach desktop and mobile screenshots and a video of changed interactions.

## Documentation and handoff

Link the example, support rows and English, Korean and Simplified Chinese docs affected by this change. Explain omissions. Record follow-up issues and the next reproducible check. Quote dated approval for any irreversible action.
