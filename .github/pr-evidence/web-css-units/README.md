# Absolute lengths from compiled CSS

The production conversion runs in Rust. `dui-built-css::cascade_model` discovers the emitted assets and calls `dui_css::parse_independent_files`. The shared parser builds typed longhands. `dui_expand::expand_model` decides their winners and resolves substitutions. The browser here only checks the evidence.

[Scope](scope.mjs) follows property and type references in the checked-in CSS grammar, excluding arguments hidden inside functions. Among the 733 Chrome names at base `50bc68afc`, 326 have direct model mappings and 610 have effective mappings including shorthands. 123 lack an effective mapping. The largest group by this measure is lengths (211), followed by colors (47) and numbers (27). These overlap. They describe grammar reach, not successful conversions.

[The test-only parent](https://github.com/de-novo/dui/commit/f5e8456c26552b0835b37e0ebe74c802932a358e) records the [baseline](before.tsv). With 154 CSS names, 138 standalone probes produced distinct values for 8px and 24px. None of those 138 matched 24px through inches, centimeters, millimeters, quarter-millimeters or picas. Seven already matched the uppercase exponent form. The remaining 16 need a visible border or an image layer. The separate companion test supplies these prerequisites. Those 16 have no standalone improvement claim.

The [fixture](../../../crates/dui-expand/tests/cascade/absolute_lengths.txt) covers 154 distinct names and six equivalent spellings per name. Each of the 924 conversions has to match the entire 24px model winner and differ from the 8px control. An invalid dimension cannot win. [Inputs](inputs.tsv) link the spellings to [84 changed model properties](properties.tsv), [83 existing value IDs](values.tsv) and [the concrete before and after values](winners.tsv). The two border-image inputs change a nine-slice value without a corresponding Web value ID. Derived optical sizing is excluded. No new support status is assigned. The ratios follow [CSS Values 4 §6.2](https://www.w3.org/TR/css-values-4/#absolute-lengths). Literal points retain their existing unit.

At each viewport Chrome accepted all 924 forms. Each changed the computed value from the previous declaration and the wrong value. Removal restored the prior value and an invalid declaration had no effect. 912 serializations matched the pixel control. [Twelve exceptions](exceptions.tsv) remain separate. Gradient stops retain their input units in ten cases. The outline offset is 23px for 6.35mm and 25.4Q in Chrome 161, compared with the mathematical 24px. The converter does not emulate this rounding.

The first invalid-value run exposed a lost grammar range. A literal `padding:-1cm` replaced a valid 24px winner with −37.795px. The matcher now checks literal bounds before expanding `<length-percentage>`. At both widths the additional browser checks preserve 16px padding under a negative length or a partly negative shorthand and accept a −24px margin. These controls add no IDs.

[Visible effects](effects.tsv) measure unmodified Chrome captures for 20 of the properties at each size. Every tile changes on omission and on the wrong value. Each matches its 24px control exactly. The movies show the prior, winning and removed declarations. The other properties have computed-style evidence only. This is input evidence and makes no GPUI claim.

## Replay

From the repository root on the same macOS host with Node 26, Chrome for Testing 161.0.8219.4, ffmpeg and locked Rust dependencies, run

```sh
bash .github/pr-evidence/web-css-units/verify.sh "$(mktemp -d)/proof"
```

The script checks the recorded tables and full-size winning frames, and keeps raw models, browser measurements, controls and movies in the output folder. At the test-only parent, run `cargo test --locked -p dui-expand --test cascade -- absolute_lengths::compiled_length_inventory --nocapture` to inspect the baseline.
