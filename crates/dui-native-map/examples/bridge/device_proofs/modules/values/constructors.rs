//! Native constructors: overloads, defaults, meshes and font modifiers.
use super::*;

#[test]
fn overload_selection_retains_the_original_member_diagnostic_and_source() {
    let fit = |name: &str, fact: V, slots: V| {
        call_as(
            name,
            "native-values.fitArguments",
            json!([fact, { "$set": slots }]),
        )
    };
    let gap = merged(json!({"path":"gap(_:)"}), dp(0));
    let rows = run(vec![
        hold("from", json!({"syntax":"inline"})),
        hold("member", arg(returns("held", json!("held")))),
        call_as(
            "box",
            "inputs.typed",
            json!(["box",{"nested":reference("member")}]),
        ),
        call_as("style", "inputs.problem", json!(["unmeasured"])),
        fit(
            "fact",
            json!({"from":reference("from"),
                "value":{"box":reference("box"),"style":reference("style")}}),
            json!(["box.nested", "style.color"]),
        ),
        same(reference("fact.from"), reference("from")),
        // The name of this member has a dot, so a path cannot reach it.
        object(Some("pairs"), "entries", json!([reference("fact.value")])),
        same(reference("pairs.0.1"), reference("member")),
        same(reference("fact.value.style"), reference("style")),
        problem_of("fact.value.style.value"),
        fit("gap", gap, json!(["length"])),
    ]);
    value(&rows[4]);
    assert_eq!(rows[5], json!(true));
    assert_eq!(value(&rows[6])[0][0], "box.nested");
    assert_eq!(rows[7], json!(true));
    assert_eq!(rows[8], json!(true));
    assert_eq!(value(&rows[9]), "unmeasured");
    assert_eq!(value(&rows[10])["value"], json!({"length":dp(0)}));
}

#[test]
fn a_dotted_argument_suppresses_just_its_own_default_and_a_zero_stays() {
    let declared = json!({"fill":arg(json!(2)),"count":arg(json!(10)),"flag":arg(json!(false))});
    let given = json!({"fill.color":arg(V::Null),"count":arg(json!(0))});
    let rows = run(vec![
        hold("declared", declared),
        call_as(
            "got",
            "native-values.withDeclared",
            json!([{"value":given}, reference("declared")]),
        ),
        same(reference("got.value.flag"), reference("declared.flag")),
    ]);
    assert_eq!(
        value(&rows[1])["value"],
        json!({"fill.color":arg(V::Null),"count":arg(json!(0)),"flag":arg(json!(false))})
    );
    assert_eq!(rows[2], json!(false));
}

#[test]
fn a_mesh_requires_every_point_and_color_and_preserves_an_explicit_false() {
    let name = "SwiftUICore.MeshGradient.init(width:height:points:colors:background:smoothsColors:colorSpace:)";
    let red = api("UIKit.UIColor.red", undefined());
    let args = json!({
        "width":arg(json!(2)),"height":arg(json!(2)),
        "points":arg(json!([[0,0],[1,0],[0,1],[1,1]])),
        "colors":arg(json!(vec![red; 4])),"smoothsColors":arg(json!(false)),
    });
    let mut steps = Steps::default();
    let mesh = steps.add(resolve("mesh", api(name, args.clone())));
    let kind = steps.add(type_of("mesh.0.value"));
    let colors = [0, 1, 2, 3].map(|i| steps.add(type_of(&format!("mesh.0.value.colors.{i}"))));
    let bad = [
        json!({"width":dp(2)}),
        json!({"points":arg(json!([]))}),
        json!({"colors":arg(json!([]))}),
        json!({"colorSpace":arg(json!("unknown"))}),
    ]
    .map(|edit| {
        steps.add(resolve("bad", api(name, merged(args.clone(), edit))));
        steps.add(problem_of("bad.0.value"))
    });
    let rows = steps.run();
    assert_eq!(value(&rows[kind]), "meshGradient");
    let mesh = resolved(&rows[mesh]);
    assert_eq!(mesh["smoothsColors"], json!(false));
    assert_eq!(list(&mesh["colors"]).len(), 4);
    for at in colors {
        assert_eq!(value(&rows[at]), "color");
    }
    for at in bad {
        assert!(said(value(&rows[at])).contains("Unresolved arguments"));
    }
}

#[test]
fn a_font_modifier_retains_untouched_members_of_the_current_call() {
    let mut steps = vec![];
    for i in 0..2 {
        let me = || reference("self");
        steps.extend([
            hold("width", arg(returns("width", json!(i)))),
            call_as(
                "self",
                "inputs.typed",
                json!(["font",{"size":dp(15),"width":reference("width"),
                    "weight":arg(json!("regular"))}]),
            ),
            resolve(
                "changed",
                api("SwiftUICore.Font.italic()", json!({"self":me()})),
            ),
            same(reference("changed.0.value.width"), reference("width")),
            same(
                reference("changed.0.value.size"),
                reference("self.value.size"),
            ),
            resolve(
                "system",
                api(
                    "SwiftUICore.Font.system(size:weight:design:)",
                    json!({"size":dp(17),"design":me()}),
                ),
            ),
            same(
                reference("system.0.value.design.value"),
                reference("self.value"),
            ),
            resolve(
                "inactive",
                api(
                    "SwiftUICore.Font.bold(_:)",
                    json!({"self":me(),"isActive":arg(json!(false))}),
                ),
            ),
            same(reference("inactive.0.value"), reference("self.value")),
        ]);
    }
    let rows = run(steps);
    assert_eq!(rows.len(), 18);
    for round in rows.chunks(9) {
        for at in [3, 4, 6, 8] {
            assert_eq!(round[at], json!(true), "step {at}");
        }
    }
}
