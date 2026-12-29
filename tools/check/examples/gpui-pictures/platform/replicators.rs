//! Checks `CAReplicatorLayer` with two independently tinted layers. Supplying the inherited
//! color only once would make an incorrect reference.
use super::{
    Result,
    json::{Json, obj, read},
    lengths::{draw_tool, fresh, given, path, proofs},
    native::Native,
    proofs::{Cells, read_proofs, write_host_proofs, write_series},
};
use crate::{
    image::{self, Image},
    jobs,
};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, ffi::OsString, fs, path::Path, process::Command};

pub const HOST: &str = "appkit-replicators";
const CELL: &str = "style.repeatedCopyColor=inherit";
const COLOR: &str = "style.repeatedCopyColor=color";
const FINDING: &str = "shown in nested (light)";
const HOME: &str = ".github/pr-evidence/appkit-ticks";
const SCENES: [&str; 4] = ["nested", "removed", "alternate", "mixed"];

fn require(is_so: bool, what: impl Into<String>) -> Result<()> {
    if is_so {
        Ok(())
    } else {
        Err(what.into().into())
    }
}

fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub fn samples(repo: &Path) -> Result<Json> {
    read(&repo.join(format!("rules/controls/measured/{HOST}.v1.json")))
}

fn view_name(view: &Json) -> String {
    let [width, height, scale] = ["width", "height", "scale"].map(|side| view[side].shown());
    format!("{width}x{height}-{scale}")
}

fn size_of(view: &Json) -> [usize; 3] {
    ["width", "height", "scale"].map(|side| view[side].number() as usize)
}

/// A picture of a whole view, with an alpha channel.
fn whole(file: &Path, view: &Json) -> Result<Image> {
    let [width, height, scale] = size_of(view);
    let picture = image::read(file)?;
    let size = [picture.width, picture.height, picture.channels];
    require(
        size == [width * scale, height * scale, 4],
        format!("{}: another size", file.display()),
    )?;
    Ok(picture)
}

/// The saved pictures of the toolkit are all there, of the right controls and views.
pub fn validate(repo: &Path, archive: &Json) -> Result<()> {
    let home = repo.join(HOME);
    let source = sha(&fs::read(home.join("reference.swift"))?);
    require(archive["sha256"].is(&source), "another reference.swift")?;
    let mut required: BTreeSet<String> = ["390x844-1", "390x844-2", "1440x920-1", "1440x920-2"]
        .map(String::from)
        .into();
    for view in archive["views"].items() {
        let name = view_name(view);
        require(
            required.remove(&name),
            format!("unexpected or duplicate view {name}"),
        )?;
        let [width, height, _] = size_of(view);
        let window = Json::from([0, 0, width, height].map(Json::from).to_vec());
        require(view["boxes"]["case"] == window, "another window")?;
        for scene in SCENES {
            let file = home.join(format!("{name}-sdk-{scene}.png"));
            let picture = whole(&file, view)?;
            require(
                view["rgba"][scene].is(&sha(&picture.pixels)),
                format!("{name} {scene}: wrong SDK view or control"),
            )?;
        }
    }
    require(required.is_empty(), "missing SDK view")
}

/// The model of one scene. Only the arguments given to the toolkit enter it.
fn copy_tree(native: &Native<'_>, input: &Json, width: usize, height: usize) -> Result<Json> {
    let location =
        || obj! { "file" => "host", "line" => 1, "column" => 1, "start" => 0, "end" => 1 };
    let layer = |name: &str| format!("QuartzCore.CALayer.{name}");
    let copies = |name: &str| format!("QuartzCore.CAReplicatorLayer.{name}");
    let frame = |sides: &Json| {
        let mut value = obj! {};
        for (at, side) in ["x", "y", "width", "height"].into_iter().enumerate() {
            value.set(side, obj! { "value" => &sides[at], "unit" => "dp" });
        }
        (layer("frame"), value)
    };
    let fill = |color: &Json| (layer("backgroundColor"), color.clone());
    let tint = |color: &Json| (copies("instanceColor"), color.clone());
    let white = Json::from([255; 4].map(Json::from).to_vec());
    let window = Json::from([0, 0, width, height].map(Json::from).to_vec());
    let mut outer = vec![frame(&window), fill(&white)];
    outer.extend(input["outer"].told().map(tint));
    let mut matrix = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]
        .map(Json::from)
        .to_vec();
    matrix[12] = input["step"][0].clone();
    matrix[13] = input["step"][1].clone();
    let mut inner = vec![
        frame(&input["frame"]),
        (copies("instanceCount"), input["count"].clone()),
        (copies("instanceTransform"), Json::Arr(matrix)),
    ];
    inner.extend(input["tint"].told().map(tint));
    let mut layers = vec![outer, inner];
    for tile in input["tiles"].items() {
        layers.push(vec![frame(&tile["frame"]), fill(&tile["color"])]);
    }
    let facts = |(path, value): (String, Json)| {
        obj! {
            "platform" => "macOS", "path" => path, "value" => value,
            "from" => obj! { "syntax" => "inline", "text" => "host", "location" => location() },
            "direction" => "ltr", "yAxis" => "down",
        }
    };
    let layers = layers.into_iter();
    let layers: Vec<Json> = layers
        .map(|layer| Json::Arr(layer.into_iter().map(facts).collect()))
        .collect();
    let convert = "adapters/native-map/offline-styles.mts#convertElements";
    let converted = native.ask(convert, [Json::Arr(layers)])?;
    let element = |at: usize, id: String, children: Vec<Json>| -> Result<Json> {
        let one = &converted[at];
        require(
            one["unresolvedStyle"].items().is_empty(),
            "unresolved style",
        )?;
        Ok(obj! {
            "kind" => "element", "tag" => "div", "id" => id, "style" => &one["style"],
            "location" => location(), "children" => children,
        })
    };
    let tiles = 0..input["tiles"].items().len();
    let tiles: Result<Vec<Json>> = tiles
        .map(|at| element(at + 2, format!("case.0.{at}"), Vec::new()))
        .collect();
    let copied = element(1, "case.0".into(), tiles?)?;
    element(0, "case".into(), vec![copied])
}

fn tints(node: &mut Json) -> Vec<&mut Json> {
    let own = node.items_mut("style").iter_mut();
    own.filter(|one| one["property"].is("repeatedCopyColor"))
        .filter_map(|one| one.get_mut("value"))
        .collect()
}

/// The trees of all scenes, which differ in the one declaration that each is about.
fn trees(
    native: &Native<'_>,
    cells: &Cells,
    inputs: &Json,
    (width, height): (usize, usize),
) -> Result<Vec<(&'static str, Json)>> {
    let build = |scene: &str| copy_tree(native, &inputs[scene], width, height);
    let [nested, removed, alternate, mixed] = SCENES.map(build);
    let (mut nested, removed, mut alternate, mixed) = (nested?, removed?, alternate?, mixed?);
    let without_child = |tree: &Json| {
        let mut tree = tree.clone();
        if let Some(child) = tree.items_mut("children").first_mut() {
            cells.remove(child, COLOR);
        }
        tree
    };
    let alone = |tree: &Json| tree.clone().with("children", Vec::<Json>::new());
    let mut untinted = alone(&nested);
    cells.remove(&mut untinted, COLOR);
    require(
        without_child(&nested) == removed
            && without_child(&alternate) == removed
            && mixed["children"] == nested["children"]
            && untinted == alone(&mixed),
        "a scene differs in another declaration",
    )?;
    let color = |value: &str| obj! { "kind" => "color", "value" => value };
    let child = |tree: &mut Json| -> Vec<Json> {
        let child = tree.items_mut("children").first_mut();
        child
            .map(|one| tints(one).into_iter().map(|tint| tint.clone()).collect())
            .unwrap_or_default()
    };
    let outer: Vec<Json> = tints(&mut nested)
        .into_iter()
        .map(|tint| tint.clone())
        .collect();
    require(
        outer == [color("#40c080ff")]
            && child(&mut nested) == [color("#40c080ff")]
            && child(&mut alternate) == [color("#ff00ffff")],
        "another tint",
    )?;
    let mut inherit = nested.clone();
    if let Some(one) = inherit.items_mut("children").first_mut() {
        for tint in tints(one) {
            *tint = obj! { "kind" => "keyword", "value" => "inherit" };
        }
    }
    let mut stripped = inherit.clone();
    cells.remove(&mut stripped, CELL);
    require(
        stripped == removed,
        "the inherited tint is no declaration of its own",
    )?;
    Ok(vec![
        ("nested", nested),
        ("removed", removed),
        ("alternate", alternate),
        ("mixed", mixed),
        ("inherit", inherit),
    ])
}

/// The pixels of a scene, which are those of the toolkit.
fn compared(view: &Json, folder: &Path, scene: &str) -> Result<Vec<u8>> {
    let report = read(&folder.join(format!("{scene}.png.json")))?;
    let is_whole = ["open", "unresolved", "unrenderable"]
        .iter()
        .all(|list| report[*list] == Json::Arr(Vec::new()));
    require(
        report["error"].is_none() && is_whole,
        format!("{scene}: not all is drawn"),
    )?;
    let boxes = report["boxes"].items();
    let is_there = |(id, sides): &(String, Json)| {
        let own = boxes.iter().find(|one| one["id"].is(id));
        own.is_some_and(|one| {
            let own = ["x", "y", "width", "height"].map(|side| one[side].clone());
            Json::Arr(own.to_vec()) == *sides
        })
    };
    let wanted = view["boxes"].entries();
    require(
        boxes.len() == wanted.len() && wanted.iter().all(is_there),
        format!("{scene}: other boxes"),
    )?;
    let picture = whole(&folder.join(format!("{scene}.png")), view)?;
    let of = if scene == "inherit" { "nested" } else { scene };
    require(
        view["rgba"][of].is(&sha(&picture.pixels)),
        format!("{scene} differs from QuartzCore"),
    )?;
    Ok(picture.pixels)
}

/// Whether every pixel of every tile of every copy has another color, and no pixel elsewhere.
/// Movement, or a change elsewhere on the page, cannot stand for a visible change.
pub fn changed(
    own: &[u8],
    other: &[u8],
    input: &Json,
    (width, scale): (usize, usize),
) -> Result<()> {
    let pixel = |bytes: &[u8], at: usize| bytes.get(at..at + 4).map(<[u8]>::to_vec);
    let number = |value: &Json| value.number() as usize;
    let [left, top] = [0, 1].map(|at| number(&input["frame"][at]));
    let [across, down] = [0, 1].map(|at| number(&input["step"][at]));
    let mut inside = 0;
    for copy in 0..number(&input["count"]) {
        for tile in input["tiles"].items() {
            let [x, y, wide, high] = [0, 1, 2, 3].map(|at| number(&tile["frame"][at]));
            for row in 0..high * scale {
                let line = (top + y + down * copy) * scale + row;
                let start = (line * width + left + x + across * copy) * scale * 4;
                for at in (start..start + wide * scale * 4).step_by(4) {
                    require(pixel(own, at) != pixel(other, at), "unchanged tile")?;
                    inside += 1;
                }
            }
        }
    }
    let pairs = own.as_chunks::<4>().0.iter().zip(other.as_chunks::<4>().0);
    let total = pairs.filter(|(a, b)| a != b).count();
    require(
        inside > 8 && inside == total,
        "change outside copied content",
    )
}

fn replay(
    (repo, native, cells): (&Path, &Native<'_>, &Cells),
    archive: &Json,
    view: &Json,
    (out, tool): (&Path, &Path),
) -> Result<()> {
    let [width, height, scale] = size_of(view);
    let folder = fresh(out, &format!("{}-", view_name(view)))?;
    let inputs = &archive["inputs"];
    let mut rows = String::new();
    for (name, root) in trees(native, cells, inputs, (width, height))? {
        let file = folder.join(format!("{name}.json"));
        let size = obj! { "value" => &inputs["nested"]["rootSize"], "unit" => "px" };
        let component = obj! {
            "id" => "host#controls", "name" => "controls", "location" => &root["location"],
            "root" => &root,
        };
        let source =
            obj! { "path" => "host", "language" => "swift", "sha256" => &archive["sha256"] };
        let model = obj! {
            "schemaVersion" => 1, "extractor" => obj! { "name" => HOST, "version" => "1" },
            "files" => [source], "components" => [component],
            "documentStyle" => obj! { "rootFontSize" => size, "colorScheme" => "light" },
        };
        fs::write(&file, model.text())?;
        let picture = folder.join(format!("{name}.png"));
        rows += &format!(
            "{}\t{}\t{width}\t{height}\t{scale}\t1\n",
            file.display(),
            picture.display()
        );
    }
    let list = folder.join("draw.tsv");
    fs::write(&list, rows)?;
    let mut command = Command::new(tool);
    command
        .arg(list)
        .env("DUI_DRAW_FONTS", repo.join("adapters/render-gpui/fonts"))
        .env("DUI_DRAW_BOXES", "1");
    jobs::run(repo, &mut command)?;
    let inherited = compared(view, &folder, "inherit")?;
    for scene in SCENES {
        let other = compared(view, &folder, scene)?;
        if scene == "nested" {
            require(
                inherited == other,
                "the inherited tint draws another picture",
            )?;
        } else {
            changed(&inherited, &other, &inputs["nested"], (width, scale))?;
        }
    }
    Ok(())
}

pub fn run(repo: &Path, args: &[OsString]) -> Result<()> {
    let known = ["--host", "--filter", "--proofs", "--tool", "--out"];
    for arg in args.iter().map(|arg| arg.to_string_lossy()) {
        require(
            !arg.starts_with("--") || known.contains(&&*arg),
            format!("unknown option {arg}"),
        )?;
    }
    let filter = given(args, "--filter");
    require(
        filter.is_none_or(|name| name.is_some_and(|name| name == "nested")),
        "the only picture is nested",
    )?;
    let file = proofs(repo, args)?;
    require(
        filter.is_none() || file.is_none(),
        "only the complete replay may write proofs",
    )?;
    let web = read(&repo.join("rules/render/web.json"))?;
    let is_gap = |row: &Json| {
        row["cell"].is(CELL)
            && row["status"].is("unsupported")
            && row["reason"].is("no-official-renderer-proof")
    };
    require(
        web["cells"].items().iter().any(is_gap),
        format!("not a host evidence gap: {CELL}"),
    )?;
    let archive = samples(repo)?;
    validate(repo, &archive)?;
    let tool = draw_tool(repo, args)?;
    let out = path(
        args,
        "--out",
        repo.join("adapters/render-gpui/target").join(HOST),
    )?;
    let (native, cells) = (Native::new(repo), Cells::of(&web));
    let mut series = obj! {};
    for view in archive["views"].items() {
        replay((repo, &native, &cells), &archive, view, (&out, &tool))?;
        let [width, height, scale] = size_of(view);
        series.set(format!("{width}x{height}@{scale}x"), "equal");
    }
    let entry = obj! {
        "host" => HOST,
        "source" => "QuartzCore CAReplicatorLayer, .github/pr-evidence/appkit-ticks/reference.swift, offscreen macOS",
        "options" => Vec::<Json>::new(),
    };
    let key = format!("{HOST} {CELL}");
    if let Some(file) = &file {
        write_host_proofs(HOST, entry.clone(), &[(CELL.into(), FINDING.into())], file)?;
        write_series(file, &[(key.clone(), series.clone())])?;
    }
    let committed = repo.join("adapters/render-gpui/fixtures/platform-verdicts.json");
    let ledger = read_proofs(&file.unwrap_or(committed))?;
    require(
        ledger["hosts"][HOST] == entry
            && ledger["cells"][key.as_str()].is(FINDING)
            && ledger["series"][key.as_str()] == series,
        "the proofs of the host are others",
    )?;
    println!("Nested replicators: 4 complete SDK comparisons, 20 exact draws");
    Ok(())
}
