use super::*;
const NS: &str = r#"xmlns:android="http://schemas.android.com/apk/res/android""#;
const PAD: &str = r#"android:paddingStart="8dp" android:paddingEnd="12dp" android:paddingTop="6dp" android:paddingBottom="10dp""#;
const ATTR: &str = "$attribute";
const SRC: &str = r#"android:src="@drawable/quarters""#;
const HORIZONTAL: &str = r#"android:orientation="horizontal""#;
const BLUE: &str = "#1b557d";
const GREEN: &str = "#217148";
const RED: &str = "#b43c23";
const ANCHORS: [&str; 2] = ["@id/a", "@id/b"];
const TINT: [&str; 2] = ["#175278", RED];
const BAR: [&str; 3] = ["progressBackgroundTint", "thumbTint", "progressTint"];

pub struct Case {
    pub id: String,
    pub input: String,
    pub values: [&'static str; 2],
    xml: String,
    bitmap: Option<String>,
}
impl Case {
    pub fn name(&self, phase: &str) -> String {
        format!("{}_{phase}", self.id)
    }
    pub fn variant(&self, i: usize) -> Result<(String, String, Option<String>)> {
        let name = self.name(PHASES[i]);
        let text = self.bitmap.as_ref().unwrap_or(&self.xml);
        ensure!(
            text.matches(ATTR).count() == 1,
            "expected one attribute in {name}"
        );
        let attr = if i == 2 {
            String::new()
        } else {
            format!("android:{}=\"{}\"", self.input, self.values[i])
        };
        let vary = |s: &str| s.replace(ATTR, &attr);
        let xml = vary(&self.xml.replace("$drawable", &name));
        Ok((name, xml, self.bitmap.as_ref().map(|s| vary(s))))
    }
}
fn size(w: i32, h: i32) -> String {
    format!(r#"android:layout_width="{w}dp" android:layout_height="{h}dp""#)
}
fn field(w: i32, h: i32, extra: &str, color: &str) -> String {
    format!(
        r#"<View {} android:background="{color}" {extra} />"#,
        size(w, h)
    )
}
fn container(tag: &str, extra: &str, children: &str) -> String {
    format!(
        "<{tag} {NS} {} android:background=\"#dbe6ef\" {extra}>\n{children}\n</{tag}>\n",
        size(164, 112)
    )
}
fn chip(baseline: i32, src: &str) -> String {
    format!(
        r#"<ImageView {} {src} android:scaleType="fitXY" android:baseline="{baseline}dp" />"#,
        size(26, 22)
    )
}
fn tile(baseline: i32) -> String {
    chip(baseline, r##"android:background="#175278""##)
}
fn dot(baseline: i32) -> String {
    tile(baseline).replace("android:scaleType=\"fitXY\" ", "")
}
fn nested(make: fn(i32) -> String) -> String {
    let col = format!(
        r#"<LinearLayout {} android:orientation="vertical" {ATTR}>{}{}</LinearLayout>"#,
        size(32, 54),
        make(6),
        make(8)
    );
    container("LinearLayout", HORIZONTAL, &(make(16) + &col))
}
#[derive(Default)]
struct Cases(Vec<Case>);
impl Cases {
    fn add(&mut self, id: &str, input: &str, values: [&'static str; 2], xml: String) {
        self.0.push(Case {
            id: id.into(),
            input: input.into(),
            values,
            xml,
            bitmap: None,
        });
    }
    fn relatives(&mut self) {
        let a = field(
            32,
            24,
            r#"android:id="@+id/a" android:layout_marginStart="36dp" android:layout_marginTop="26dp""#,
            BLUE,
        );
        let b = field(
            36,
            26,
            r#"android:id="@+id/b" android:layout_marginStart="90dp" android:layout_marginTop="60dp""#,
            GREEN,
        );
        let relative = |extra: &str| {
            container(
                "RelativeLayout",
                PAD,
                &format!("{a}{b}{}", field(16, 12, extra, RED)),
            )
        };
        for rule in [
            "above",
            "below",
            "toLeftOf",
            "toRightOf",
            "toStartOf",
            "toEndOf",
            "alignStart",
            "alignEnd",
            "alignLeft",
            "alignRight",
            "alignTop",
            "alignBottom",
        ] {
            self.add(
                &format!("relative_{}", rule.to_lowercase()),
                &format!("layout_{rule}"),
                ANCHORS,
                relative(ATTR),
            );
        }
        for (id, axis) in [
            ("sibling_pair", "layout_below"),
            ("sibling_tie", "layout_alignBottom"),
        ] {
            self.add(id,axis,ANCHORS,relative(r#"$attribute android:layout_toEndOf="@id/a" android:layout_marginStart="4dp" android:layout_marginTop="3dp""#));
        }
    }
    fn gravity(&mut self) {
        let delta = r#"android:layout_marginStart="8dp" android:layout_marginEnd="4dp" android:layout_marginTop="6dp" android:layout_marginBottom="2dp""#;
        for (suffix, extra) in [("plain", ""), ("margins", delta)] {
            let child = field(44, 28, &format!("{ATTR} {extra}"), RED);
            for (prefix, tag, dir, values) in [
                ("frame", "FrameLayout", "", ["center", "end|bottom"]),
                (
                    "row",
                    "LinearLayout",
                    r#" android:orientation="horizontal" android:baselineAligned="false""#,
                    ["center_vertical", "bottom"],
                ),
                (
                    "column",
                    "LinearLayout",
                    r#" android:orientation="vertical""#,
                    ["center_horizontal", "end"],
                ),
            ] {
                self.add(
                    &format!("{prefix}_{suffix}"),
                    "layout_gravity",
                    values,
                    container(tag, &format!("{PAD}{dir}"), &child),
                );
            }
        }
        for dir in ["horizontal", "vertical"] {
            self.add(
                &format!("gravity_{dir}"),
                "gravity",
                ["center", "end|bottom"],
                container(
                    "LinearLayout",
                    &format!(r#"{PAD} android:orientation="{dir}" {ATTR}"#),
                    &(field(44, 28, "", RED) + &field(28, 36, "", BLUE)),
                ),
            );
        }
        for part in [
            "padding",
            "paddingStart",
            "paddingTop",
            "paddingHorizontal",
            "paddingVertical",
        ] {
            self.add(
                &format!("frame_{}", part.to_lowercase()),
                part,
                ["20dp", "8dp"],
                container("FrameLayout", ATTR, &field(44, 28, "", RED)),
            );
        }
    }
    fn artwork(&mut self) {
        let image = |extra: &str| format!("<ImageView {NS} {} {SRC} {extra} />\n", size(96, 56));
        for (id, values) in [
            ("scale_fit", ["fitStart", "fitEnd"]),
            ("scale_crop", ["centerCrop", "fitXY"]),
            ("scale_inside", ["centerInside", "center"]),
        ] {
            self.add(id, "scaleType", values, image(ATTR));
        }
        let fit = r#"android:scaleType="fitXY""#;
        self.add(
            "image_color",
            "tint",
            ["#b4437894", "#de73422b"],
            image(&format!("{ATTR} {fit}")),
        );
        self.add(
            "image_blend",
            "tintMode",
            ["src_in", "multiply"],
            image(&format!("{ATTR} android:tint=\"#a0c04020\" {fit}")),
        );
        self.add(
            "image_inset",
            "padding",
            ["12dp", "6dp"],
            image(&format!("{ATTR} {fit}")),
        );
        for key in ["filter", "mipMap"] {
            self.0.push(Case {
                id: format!("bitmap_{}", key.to_lowercase()),
                input: key.into(),
                values: ["true", "false"],
                xml: image(fit)
                    .replace("quarters", "$drawable")
                    .replace("96dp", "37dp")
                    .replace("56dp", "27dp"),
                bitmap: Some(format!("<bitmap {NS} {SRC} {ATTR} />\n")),
            });
        }
        let marker = tile(6).replace(r#"android:baseline="6dp""#, ATTR);
        self.add(
            "baseline_image",
            "baseline",
            ["6dp", "20dp"],
            container("LinearLayout", HORIZONTAL, &(tile(16) + &marker)),
        );
        let anchor = |id: &str, top: i32, base| {
            tile(base).replace("<ImageView ",&format!(r#"<ImageView android:id="@+id/{id}" android:layout_marginTop="{top}dp" android:layout_marginStart="44dp" "#))
        };
        let children = anchor("a", 20, 16)
            + &anchor("b", 54, 10)
            + &tile(8).replace("<ImageView ", "<ImageView $attribute ");
        self.add(
            "relative_baseline",
            "layout_alignBaseline",
            ANCHORS,
            container("RelativeLayout", PAD, &children),
        );
        self.add(
            "baseline_child",
            "baselineAlignedChildIndex",
            ["1", "0"],
            nested(|n| chip(n, SRC)),
        );
    }
    fn rails(&mut self, scroll: &str) {
        let slider = |extra: &str| {
            format!(
                "<SeekBar {NS} {} android:max=\"100\" android:progress=\"40\" {ATTR} {extra} />\n",
                size(160, 48)
            )
        };
        self.add(
            "split_disabled",
            "splitTrack",
            ["true", "false"],
            slider(r#"android:enabled="false""#),
        );
        self.add("split_enabled", "splitTrack", ["true", "false"], slider(""));
        for key in BAR {
            self.add(
                &format!("seek_{}", key.to_lowercase()),
                key,
                TINT,
                slider(""),
            );
        }
        self.add(
            "scroll_side",
            "verticalScrollbarPosition",
            ["right", "left"],
            scroll.into(),
        );
        let rtl = r#"android:layoutDirection="rtl" "#;
        for (suffix, dir) in [("ltr", ""), ("rtl", rtl)] {
            let padding = format!("{dir}{PAD}");
            let fixed = field(30, 18, r#"android:layout_gravity="start|top""#, BLUE);
            self.add(
                &format!("stack_{suffix}"),
                "layout_gravity",
                ["end|bottom", "center"],
                container(
                    "FrameLayout",
                    &padding,
                    &(fixed + &field(24, 16, ATTR, RED)),
                ),
            );
            self.add(
                &format!("gravity_x_{suffix}"),
                "layout_gravity",
                ["end", "center_horizontal"],
                container("FrameLayout", &padding, &field(24, 16, ATTR, RED)),
            );
            let a = field(
                38,
                20,
                r#"android:id="@+id/a" android:layout_marginStart="38dp""#,
                BLUE,
            );
            let b = field(
                28,
                18,
                r#"android:id="@+id/b" android:layout_marginStart="86dp""#,
                GREEN,
            );
            self.add(
                &format!("relative_end_{suffix}"),
                "layout_toEndOf",
                ANCHORS,
                container(
                    "RelativeLayout",
                    &padding,
                    &(a + &b + &field(16, 12, ATTR, RED)),
                ),
            );
        }
        self.add(
            "baseline_boxes",
            "baselineAlignedChildIndex",
            ["1", "0"],
            nested(dot),
        );
        self.add(
            "scroll_rtl",
            "verticalScrollbarPosition",
            ["right", "left"],
            scroll.replace(ATTR, &format!(r#"{ATTR} android:scrollY="20dp" {rtl}"#)),
        );
        for key in BAR {
            self.add(
                &format!("rail_{}", key.to_lowercase()),
                key,
                TINT,
                format!(
                    r#"<SeekBar {NS} {} android:max="100" android:progress="50" {ATTR} />"#,
                    size(160, 18)
                ),
            );
        }
    }
    fn chains(&mut self) {
        let seed = field(30, 24, r#"android:id="@+id/seed""#, "#af9f3e");
        let a = field(
            42,
            32,
            r#"android:id="@+id/a" android:layout_below="@id/seed" android:layout_toEndOf="@id/seed""#,
            BLUE,
        );
        let b = field(
            32,
            24,
            r#"android:id="@+id/b" android:layout_below="@id/a" android:layout_toEndOf="@id/a""#,
            GREEN,
        );
        for rule in ["above", "toLeftOf", "toStartOf"] {
            self.add(
                &format!("chain_{}", rule.to_lowercase()),
                &format!("layout_{rule}"),
                ANCHORS,
                container(
                    "RelativeLayout",
                    PAD,
                    &format!("{seed}{a}{b}{}", field(16, 12, ATTR, RED)),
                ),
            );
        }
        for tag in ["FrameLayout", "LinearLayout", "RelativeLayout"] {
            self.add(
                &format!("clip_{}", tag.to_lowercase()),
                "clipToPadding",
                ["false", "true"],
                container(
                    tag,
                    &format!("{PAD} {ATTR}"),
                    &field(32, 20, r#"android:layout_marginTop="-4dp""#, RED),
                ),
            );
        }
    }
}
pub fn cases() -> Result<Vec<Case>> {
    let mut cases = Cases::default();
    cases.relatives();
    cases.gravity();
    cases.artwork();
    let scroll = fs::read_to_string(root().join(RES).join("layout/scrollbar_left.xml"))?
        .replace(r#"android:verticalScrollbarPosition="left""#, ATTR);
    cases.rails(&scroll);
    cases.chains();
    Ok(cases.0)
}
pub fn resources(cases: &[Case]) -> Result<Resources> {
    let mut res = Resources::default();
    for c in cases {
        for i in 0..3 {
            let (name, xml, bitmap) = c.variant(i)?;
            if let Some(bitmap) = bitmap {
                res.drawables.push((name.clone(), bitmap));
            }
            res.layouts.push((name, xml));
        }
    }
    Ok(res)
}
pub fn write(res: &Path) -> Result<()> {
    let png = "drawable-nodpi/quarters.png";
    fs::create_dir_all(res.join("drawable-nodpi"))?;
    exclusive(&res.join(png), &fs::read(root().join(RES).join(png))?)?;
    resources(&cases()?)?.write(res)
}
