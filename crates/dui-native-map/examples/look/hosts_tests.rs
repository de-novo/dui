use super::*;
use std::{path::PathBuf, sync::Mutex};

/// A folder with the sources of the hosts and room for what they draw, removed at the end.
struct Room(PathBuf);
impl Drop for Room {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
impl Room {
    fn new(name: &str) -> Self {
        let name = format!("dui-hosts-{name}-{}", std::process::id());
        let room = Self(std::env::temp_dir().join(name));
        for host in ["appkit-host", "uikit-host", "host-shared"] {
            let host = room.path(&format!("scripts/{host}"));
            folder(&host).expect("a folder");
            for name in ["b.swift", "a.swift", "Info.plist"] {
                write(&format!("{host}/{name}"), "").expect(name);
            }
        }
        room
    }
    fn path(&self, name: &str) -> String {
        self.0.join(name).to_string_lossy().into_owned()
    }
    /// Draws with these commands and returns them as they came, without the name of the folder.
    fn with<T>(
        &self,
        said: impl Fn(&str, &[&str]) -> Said + Sync,
        draw: impl FnOnce(Mac) -> T,
    ) -> (T, Vec<String>) {
        let (scripts, target) = (self.path("scripts/"), self.path("target/"));
        let commands = Mutex::new(Vec::new());
        let run = |command: &str, args: &[&str]| {
            let line = format!("{command} {}", args.join(" ")).replace(&self.path(""), "");
            commands.lock().expect("the commands").push(line);
            Ok(said(command, args))
        };
        let mac = Mac {
            run: &run,
            scripts: &scripts,
            target: &target,
        };
        let drawn = draw(mac);
        (drawn, commands.into_inner().expect("the commands"))
    }
}
fn said(out: &str) -> Said {
    Said {
        out: out.to_owned(),
        errors: String::new(),
        ended: true,
    }
}
/// What follows an option.
fn after<'a>(args: &[&'a str], option: &str) -> Option<&'a str> {
    let at = args.iter().position(|one| *one == option)?;
    args.get(at + 1).copied()
}
const ALL: Drawing = Drawing {
    tint: FIRST,
    only: None,
};
const SOME: Drawing = Drawing {
    tint: "#ff9500",
    only: Some(&["button", "list"]),
};
const CASE: &str = r##""kind":"button","empty":{},"box":{"width":0,"height":0},"scenes":{"light":{"ink":{"x":1},"picture@2x":"p"},"dark":{"ink":{"x":1},"fill":"#ff0000"},"light-inactive":{"ink":{"x":2},"none":{}},"dark-inactive":{}}"##;
const COMPACT: &str = r##"{"kind":"button","scenes":{"light":{"ink":{"x":1}},"dark":{"fill":"#ff0000"},"light-inactive":{"ink":{"x":2}},"dark-inactive":{}}}"##;

#[test]
fn appkit_draws_its_shares_as_an_app_with_an_accent() {
    let room = Room::new("appkit");
    let draws = |command: &str, args: &[&str]| {
        if let Some(part) = after(args, "--part") {
            let part = &part[..1];
            let at = 9 - part.parse::<i32>().expect("a part");
            let facts = format!(
                r#"{{"colors":{{"part":{part}}},"cases":[{{"at":{at},"id":"case-{at}",{CASE}}}]}}"#
            );
            write(&format!("{}facts-{part}.json", args[0]), &facts).expect("facts");
        }
        if command == "xcrun" && args.contains(&"swiftc") {
            write(args[args.len() - 1], "host").expect("a host");
        }
        said("")
    };
    let ((all, some), commands) = room.with(draws, |mac| {
        let host = mac.appkit_host().expect("a host");
        let all = mac.appkit(&host, ALL, false).expect("all");
        (all, mac.appkit(&host, SOME, true).expect("some"))
    });
    // The cases stand in the order of the host, and the colors are those of the first share.
    let cases = |ids: [i32; 4]| {
        let cases = ids.map(|at| format!(r#""case-{at}":{COMPACT}"#)).join(",");
        format!(r#"{{"colors":{{"part":0}},"cases":{{{cases}}}}}"#)
    };
    for facts in [&all, &some] {
        assert_eq!(flat(facts, ""), Ok(cases([6, 7, 8, 9])));
    }
    let file = room.path("target/appkit-host-seeded/measured.v1.json");
    assert_eq!(read(&file), Ok(all.clone()));
    assert!(!Path::new(&room.path("target/appkit-host-seeded/ff9500/measured.v1.json")).exists());
    let app = "target/appkit-host-seeded/appkit-host.app";
    assert_eq!(
        commands[..3],
        [
            "xcrun --sdk macosx swiftc -O -target arm64-apple-macos26.0 scripts/appkit-host/a.swift scripts/appkit-host/b.swift scripts/host-shared/a.swift scripts/host-shared/b.swift -o target/appkit-host/appkit-host".to_owned(),
            format!("xcrun actool target/appkit-host-seeded/Colors.xcassets --compile {app}/Contents/Resources --platform macosx --minimum-deployment-target 26.0"),
            format!("codesign --sign - --force {app}"),
        ]
    );
    let last = format!(
        "{app}/Contents/MacOS/appkit-host target/appkit-host-seeded/ff9500/ --scales 2 --skip {LEFT_OUT} --part 3/4 --only button,list"
    );
    assert!(commands.contains(&last), "{commands:#?}");
    assert_eq!(commands.len(), 13);
    let color =
        room.path("target/appkit-host-seeded/Colors.xcassets/Accent.colorset/Contents.json");
    let color = flat(&read(&color).expect("the accent"), "").expect("the accent");
    assert!(color.contains(r#""red":"0xff","green":"0x95","blue":"0x00","alpha":"1.000""#));
    // The first color can stay as it was drawn last.
    let (again, commands) = room.with(draws, |mac| mac.appkit("none", ALL, true));
    assert_eq!((again, commands.len()), (Ok(all), 0));
}
#[test]
fn catalyst_draws_with_the_tint_of_the_window() {
    let room = Room::new("catalyst");
    let draws = |_: &str, args: &[&str]| {
        if after(args, "--tint").is_some() {
            let facts = format!(r#"{{"colors":{{}},"cases":{{"b":{{{CASE}}},"a":{{{CASE}}}}}}}"#);
            write(&format!("{}facts.json", args[0]), &facts).expect("facts");
        }
        said("/SDK\n")
    };
    let (facts, commands) = room.with(draws, |mac| {
        let host = mac.catalyst_host()?;
        mac.catalyst(&host, ALL)?;
        mac.catalyst(&host, SOME)
    });
    let expected = format!(r#"{{"colors":{{}},"cases":{{"b":{COMPACT},"a":{COMPACT}}}}}"#);
    assert_eq!(facts.and_then(|facts| flat(&facts, "")), Ok(expected));
    let host = "target/uikit-host/uikit-host.app/Contents/MacOS/uikit-host";
    assert!(commands[1].contains(" -Fsystem /SDK/System/iOSSupport/System/Library/Frameworks "));
    assert_eq!(
        commands[3..],
        [
            format!("{host} target/uikit-host-seeded/ --scales 1,2 --tint #2e7d32"),
            format!(
                "{host} target/uikit-host-seeded/ff9500/ --scales 2 --tint #ff9500 --only button,list"
            ),
        ]
    );
    let fails = |_: &str, _: &[&str]| Said {
        ended: false,
        errors: "no SDK".to_owned(),
        ..said("")
    };
    let (failed, _) = room.with(fails, |mac| mac.catalyst_host());
    assert_eq!(
        failed,
        Err("xcrun --sdk macosx --show-sdk-path: no SDK".to_owned())
    );
}
/// `twice` stops the host each time, `once` only the first time, and the host begins again behind
/// or with them.
#[test]
fn an_iphone_goes_on_after_a_case_that_stops_the_host() {
    let room = Room::new("phone");
    let stopped = Mutex::new(false);
    let draws = |_: &str, args: &[&str]| {
        if args.contains(&"devices") {
            return said(
                r#"{"devices":{"tvOS":[{"name":"iPhone","udid":"no"}],"iOS-26":[{"name":"iPad","udid":"no"},{"name":"iPhone 17","udid":"yes"}]}}"#,
            );
        }
        if args.contains(&"--list") {
            return said("a\ntwice\nc\nd\ne\nonce\nf\n");
        }
        let Some(names) = after(args, "--cases") else {
            return said("");
        };
        let folder_of = args[5];
        folder(&format!("{folder_of}/pictures")).expect("a folder");
        let facts = r#"{"system":{"os":"iOS"},"colors":{"tintColor":"t"}}"#;
        write(&format!("{folder_of}/facts.json"), facts).expect("facts");
        let file = format!("{folder_of}/cases.jsonl");
        let mut told = fs::read_to_string(&file).unwrap_or_default();
        let mut errors = String::new();
        let mut ended = true;
        for name in names.split(',').filter(|name| *name != "none") {
            errors += &format!("case {name}\n");
            let is_first =
                name == "once" && !std::mem::replace(&mut *stopped.lock().expect("once"), true);
            if name == "twice" || is_first {
                ended = false;
                break;
            }
            told += &format!(r#"{{"name":"{name}","id":"{name}/1","facts":{{{CASE}}}}}"#);
            told += "\n";
            write(&format!("{folder_of}/pictures/{name}.png"), "").expect("a picture");
        }
        write(&file, &told).expect("cases");
        Said {
            errors,
            ended,
            ..said("")
        }
    };
    let (facts, commands) = room.with(draws, |mac| {
        let phone = mac.phone_host()?;
        mac.phone(&phone, ALL)
    });
    let cases = ["a", "c", "d", "e", "once", "f"];
    let cases = cases
        .map(|name| format!(r#""{name}/1":{COMPACT}"#))
        .join(",");
    let expected = format!(
        r#"{{"system":{{"os":"iOS"}},"colors":{{"tintColor":"t"}},"unanswered":["twice"],"cases":{{{cases}}}}}"#
    );
    assert_eq!(facts.and_then(|facts| flat(&facts, "")), Ok(expected));
    let pictures = names(&room.path("target/uikit-phone-seeded/pictures"));
    assert_eq!(pictures.map(|names| names.len()), Ok(6));
    let asked = commands
        .iter()
        .filter_map(|line| line.split_once("--cases "));
    let mut asked: Vec<_> = asked.map(|(_, asked)| asked).collect();
    asked.sort_unstable();
    let with = |names: &str| format!("{names} --tint #2e7d32");
    assert_eq!(
        asked,
        [
            "a,e",
            "c,f",
            "d",
            "none",
            "once",
            "once",
            "twice,once",
            "twice,once"
        ]
        .map(with)
    );
    let silent = |_: &str, args: &[&str]| match args.contains(&"--list") {
        true => said("a"),
        false => Said {
            ended: false,
            errors: "no runtime".to_owned(),
            ..said("")
        },
    };
    let phone = Phone {
        device: "yes".to_owned(),
        executable: "host".to_owned(),
    };
    let (failed, _) = room.with(silent, |mac| mac.phone(&phone, ALL));
    assert_eq!(failed, Err("the host did not start: no runtime".to_owned()));
}
