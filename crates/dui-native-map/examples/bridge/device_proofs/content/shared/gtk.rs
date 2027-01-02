use super::*;
fn gtk(kind: &str, args: V) -> V {
    root("gtk", kind, args)
}
#[test]
fn range_labels_icon_sizes_inversion_and_orientation() {
    let paintable = node(
        "GtkIconPaintable",
        json!({"icon-name":"mail-unread-symbolic","size":48}),
    );
    let mut inputs = vec![
        gtk("GtkScale", json!({"value":0.4,"digits":2})),
        gtk("GtkScale", json!({"value":0.4,"draw-value":true})),
        gtk(
            "GtkScale",
            json!({"value":0.4,"draw-value":true,"digits":2,"value-pos":"GTK_POS_LEFT"}),
        ),
        gtk("GtkPicture", json!({"paintable":paintable})),
        gtk("GtkImage", json!({"paintable":paintable})),
    ];
    for kind in ["GtkScale", "GtkLevelBar", "GtkCellRendererProgress"] {
        for inverted in [true, false] {
            inputs.push(gtk(kind, json!({"value":0.4,"inverted":inverted})));
        }
    }
    for orientation in ["horizontal", "vertical"] {
        inputs.push(gtk(
            "GtkScale",
            json!({"value":0.4,"orientation":orientation}),
        ));
    }
    let r = trees(inputs);
    assert!(r[0]["control"].get("variant").is_none() && texts(&r[0]).is_empty());
    assert_eq!(r[1]["control"]["variant"], "value-top");
    assert_eq!(texts(&r[1]), ["0.4"]);
    assert_eq!(r[2]["control"]["variant"], "value-left");
    assert_eq!(r[2]["control"]["numbers"], json!({"value":0.4}));
    assert_eq!(texts(&r[2]), ["0.40"]);
    for (i, size) in [(3, 48), (4, 16)] {
        let sizes: V = rows(&r[i]["style"])
            .filter(|s| s["property"] == "fontSize")
            .map(|s| s["value"]["value"].clone())
            .collect();
        assert_eq!(sizes, json!([size]));
    }
    for pair in r[5..11].as_chunks::<2>().0 {
        assert_eq!(pair[0]["control"]["numbers"]["inverted"], 1);
        assert!(pair[1]["control"]["numbers"].get("inverted").is_none());
    }
    assert!(r[11]["control"].get("variant").is_none());
    assert_eq!(r[12]["control"]["variant"], "vertical");
}
#[test]
fn marks_and_sort_indicators() {
    let missing = json!({"$undefined":true});
    let mark = |value: V, position: &str, label: V| {
        node(
            "mark",
            json!({"value":value,"position":position,"label":label}),
        )
    };
    let scale = |marks: V| gtk("GtkScale", json!({"value":0.4,"marks":marks}));
    let column = |args: V| node("GtkTreeViewColumn", args);
    let name = column(json!({"title":"Name"}));
    let asc = column(json!({"title":"Name","sort-indicator":true}));
    let r = trees([
        scale(json!([
            mark(json!(0), "bottom", json!("Low")),
            mark(json!(1), "GTK_POS_RIGHT", missing.clone()),
            mark(json!(0.5), "top", json!("<b>Half</b>"))
        ])),
        scale(json!([mark(missing.clone(), "top", missing.clone())])),
        scale(json!([mark(json!(0), "middle", missing)])),
        gtk(
            "GtkTreeView",
            json!({"columns":[name,column(json!({"title":"Size","sort-order":"descending"}))]}),
        ),
        gtk(
            "GtkTreeView",
            json!({"columns":[name,column(json!({"title":"Size","sort-indicator":true}))]}),
        ),
        gtk(
            "GtkTreeView",
            json!({"columns":[column(json!({"title":"Name","sort-indicator":true,"sort-order":"descending"}))]}),
        ),
        gtk(
            "GtkTreeView",
            json!({"gtk-alternative-sort-arrows":true,"columns":[asc]}),
        ),
    ]);
    assert_eq!(
        r[0]["control"]["numbers"],
        json!({"value":0.4,"mark-after-1":0,"mark-after-2":1,"mark-before-1":0.5})
    );
    assert_eq!(texts(&r[0]), ["Low", "Half"]);
    for v in &r[1..3] {
        assert_eq!(v["control"]["numbers"], json!({"value":0.4}));
    }
    assert!(r[3]["children"][0]["control"].get("numbers").is_none());
    assert_eq!(
        r[4]["children"][0]["control"]["numbers"],
        json!({"ascending":1})
    );
    for v in &r[5..] {
        assert_eq!(
            v["children"][0]["control"]["numbers"],
            json!({"descending":0})
        );
    }
}
#[test]
fn stack_attention_and_inscription_cut() {
    let page = |name: &str| {
        node(
            "GtkStackPage",
            json!({"name":name,"title":name.to_uppercase(),"child":node("GtkLabel",json!({"label":"inside"}))}),
        )
    };
    let mut two = page("two");
    two["arguments"]["needs-attention"] = json!(true);
    let stack = node(
        "GtkStack",
        json!({"pages":[page("one"),two],"visible-child-name":"two"}),
    );
    let r = trees([
        gtk("GtkStackSwitcher", json!({"stack":stack})),
        gtk(
            "GtkInscription",
            json!({"text":"Long","text-overflow":"ellipsize-start"}),
        ),
        gtk(
            "GtkInscription",
            json!({"text":"Long","text-overflow":"ellipsize-end","nat-lines":3}),
        ),
    ]);
    assert_eq!(texts(&r[0]), ["ONE", "TWO"]);
    let controls: V = rows(&r[0]["children"])
        .map(|n| {
            let c = &n["control"];
            json!([c["kind"], c["state"], c["numbers"]])
        })
        .collect();
    assert_eq!(
        controls,
        json!([["segment",null,null],["segment",["selected"],{"attention":1}]])
    );
    assert_eq!(
        styles(&r[1]),
        json!({"overflowX":"hidden","overflowY":"hidden","whiteSpace":"nowrap","inlineTruncation":"ellipsis","truncationPosition":"start"})
    );
    assert!(r[2].get("style").is_none());
    assert!(
        r[2]["unresolvedStyle"][0]["reason"]
            .as_str()
            .expect("gap")
            .contains("text-overflow")
    );
}

mod model_lists;
mod shown;
mod styles;
