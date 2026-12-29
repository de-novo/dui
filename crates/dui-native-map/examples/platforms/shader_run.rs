//! The drawings of recorded shaders, and the sandbox that runs one.
use super::*;

fn recorded() -> &'static V {
    read("fixtures/native-shaders/drawings.json")
}
fn record(name: impl Js) -> V {
    let name = json!(name);
    recorded()["cases"][word(&name)]["commands"][0]["image"]["execution"].clone()
}
#[test]
fn a_drawing_of_a_shader_stands_around_its_element_as_far_as_the() {
    let views = keep(&pairs(&recorded()["cases"]), |row| {
        truthy(&row[1]["replacesElement"])
    });
    same!(
        each_of(&views, |row2| row2[0].clone()),
        ["chain", "color", "distortion", "grouped", "layer"]
    );
    for row3 in list(&views) {
        check(
            &script("shader-run.mjs#drawing", json!([record(&row3[0])])),
            &row3[1],
            word(&row3[0]),
        );
    }
    same!(recorded()["cases"]["distortion"]["replacesElement"], {"x": -6, "y": 0, "width": 84, "height": 40});
    same!(recorded()["cases"]["distortion"]["width"], 96);
}

#[test]
fn the_files_of_the_fixtures_are_the_pictures_their_records_name() {
    for name in list(&keys(&recorded()["cases"])) {
        let sha256 = &record(name)["sha256"];
        let file = format!("fixtures/native-shaders/asset-{}.png", word(sha256));
        check(&json!(sha256_of(&file)), sha256, word(name));
    }
}

#[test]
fn swiftui_runs_a_shader_on_each_thing_the_content_paints() {
    same!(size(&record("color")["contentSha256"]), 3);
    same!(size(&record("grouped")["contentSha256"]), 1);
    assert!(!equal(
        &record("color")["sha256"],
        &record("grouped")["sha256"]
    ));
    assert!(!known(&record("paint")["contentSha256"]));
}

#[test]
fn a_shader_in_a_canvas_gets_the_bounds_swiftui_gives_it_there() {
    fn values(name: impl Js) -> V {
        each_of(&record(&name)["programs"][0]["arguments"], |one| {
            one["values"].clone()
        })
    }
    same!(values("canvas-layer"), [[3], [0, 0, 0, 0]]);
    same!(values("canvas-paint")[0], [20, 10, 42, 20]);
    let paint = json!([{"effect": "paint", "function": "f", "arguments": [{"kind": "boundingRect"}]}, {"effect": "paint", "function": "g"}]);
    let programs = script("shader-run.mjs#canvasPrograms", json!([paint]));
    same!(programs[0]["arguments"], [{"kind": "float", "values": [0, 0, 0, 0]}]);
    assert!(!known(&programs[1]["arguments"]));
}

#[test]
fn a_shader_in_a_canvas_is_one_picture_among_its_commands_cut_by_the() {
    let made4 = script(
        "shader-run.mjs#canvasCommands",
        json!([record("canvas-distortion")]),
    );
    let rest = slice(&made4, 1, None);
    same!(
        json!([
            made4[0]["op"],
            made4[0]["x"],
            made4[0]["y"],
            made4[0]["width"],
            made4[0]["height"],
            size(&rest)
        ]),
        ["image", -6, 0, 96, 40, 0]
    );
    let path = json!({"segments": [{"type": "move", "x": 0, "y": 0}]});
    let commands = script(
        "shader-run.mjs#canvasCommands",
        json!([record("canvas-paint"), path]),
    );
    same!(
        each_of(&commands, |row5| row5["op"].clone()),
        ["save", "clip", "image", "restore"]
    );
    same!(commands[1]["path"], path);
}

#[test]
fn a_picture_is_used_again_only_when_nothing_that_decides_it_changed() {
    let made6 = record("distortion");
    let planned = without(&made6, &["sha256"]);
    assert!(truthy(&script(
        "shader-run.mjs#sameRun",
        json!([record("distortion"), planned])
    )));
    for change in list(
        &json!([{"width": 85}, {"scale": 3}, {"timeMs": 300}, {"contentSha256": []}, {"tools": []}, {"programs": [with(planned["programs"][0].clone(), json!({"arguments": [{"kind": "float", "values": [0.5]}]}))]}, {"programs": [with(planned["programs"][0].clone(), json!({"dithersColor": true}))]}, {"programs": [with(planned["programs"][0].clone(), json!({"librarySha256": "0".repeat(64)}))]}]),
    ) {
        assert!(
            !truthy(&script(
                "shader-run.mjs#sameRun",
                json!([record("distortion"), with(planned.clone(), change.clone())])
            )),
            "{}",
            change.clone().to_string()
        );
    }
}

#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "needs the sandbox-exec of a Mac")]
fn the_sandbox_keeps_a_run_from_the_network_the_users_files_and_other() {
    let own = |name: &str| {
        let made = std::env::temp_dir().join(format!("dui-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&made).expect("a folder of the test");
        made.canonicalize().expect("its real path")
    };
    let [folder, other] = ["sandbox", "other"].map(own);
    std::fs::write(other.join("secret"), "secret").expect("a secret");
    std::fs::write(folder.join("own"), "own").expect("an own file");
    let confined = |command: &str, args: V, limit: V| {
        let place = json!({"folder": folder, "sdk": ""});
        let args = json!([place, command, args, limit]);
        script("confined.mjs#confined", args)
    };
    let given = [
        ("/bin/cat", json!([folder.join("own")])),
        ("/usr/bin/touch", json!([folder.join("new")])),
    ]
    .map(|(command, args)| confined(command, args, undef()));
    let refused = [
        ("/bin/cat", json!([other.join("secret")])),
        ("/bin/ls", json!(["/Users"])),
        ("/usr/bin/touch", json!([other.join("new")])),
        ("/usr/bin/nc", json!(["-v", "-w", "1", "127.0.0.1", "9"])),
    ]
    .map(|(command, args)| confined(command, args, undef()));
    let late = confined("/bin/sleep", json!(["5"]), json!(200));
    for one in [folder, other] {
        std::fs::remove_dir_all(one).expect("the folder of the test goes");
    }
    same!(json!(given), [null, null]);
    for problem in &refused {
        says(problem, &["not permitted"]);
    }
    says(&late, &["did not end in 0.2 seconds"]);
}

#[test]
#[cfg_attr(target_os = "macos", ignore = "a Mac has the sandbox")]
fn a_system_without_a_sandbox_runs_nothing_and_says_so() {
    let run = script("shader-run.mjs#runShaders", json!([{}, {}]));
    says(&run["reason"], &["no sandbox-exec"]);
}
