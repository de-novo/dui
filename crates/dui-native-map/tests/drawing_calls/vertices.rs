use super::*;

const COLORS: [&str; 3] = ["#ff0000", "#00ff00", "#0000ff"];
fn triangle() -> V {
    json!([10, 10, 90, 10, 50, 90])
}
/// The commands of a triangle with some of its arguments replaced.
fn mesh(more: V) -> Vec<V> {
    let mut v = json!({"positions":triangle(),"colors":COLORS});
    for (key, value) in more.as_object().expect("fields") {
        v[key] = value.clone()
    }
    draw(&[canvas("drawVertices", v)], [100., 100.])
}
fn twice<T: Clone>(l: &[T]) -> Vec<T> {
    [l, l].concat()
}

#[test]
fn the_modes_make_triangles_of_consecutive_vertices() {
    // Each vertex by its x, and none of the triangles flat.
    let of = |mode, count: i32| -> Vec<Vec<f64>> {
        let positions: Vec<_> = (0..count).flat_map(|x| [x, x * x]).collect();
        let colors = vec!["#ff0000"; count as usize];
        let commands = mesh(json!({"mode":mode,"positions":positions,"colors":colors}));
        let source = &commands[0]["paint"]["source"];
        let x = |k: &V| source["points"][k.as_u64().expect("an index") as usize][0].as_f64();
        array(&source["triangles"])
            .iter()
            .map(|t| array(t).iter().filter_map(x).collect())
            .collect()
    };
    assert_eq!(of("triangles", 7), [[0., 1., 2.], [3., 4., 5.]]);
    assert_eq!(of("triangleStrip", 4), [[0., 1., 2.], [1., 2., 3.]]);
    assert_eq!(of("triangleFan", 4), [[0., 1., 2.], [0., 2., 3.]]);
    says(&mesh(json!({"mode":"quads"})), "the vertex mode quads");
}

#[test]
fn the_triangles_are_one_fill_with_a_color_at_each_corner() {
    let commands = mesh(json!({"mode":"triangles"}));
    assert_eq!(commands.len(), 1);
    same(
        &commands[0]["paint"]["source"],
        json!({"kind":"mesh","points":[[10,10],[90,10],[50,90]],
            "colors":["#ff0000ff","#00ff00ff","#0000ffff"],"triangles":[[0,1,2]]}),
    );
    // Two triangles that go around in opposite ways do not cut a hole where they overlap.
    let both = mesh(json!({"positions":[10,10,90,10,50,90,20,10,60,80,80,10],
        "colors":twice(&COLORS)}));
    let segments = array(&both[0]["path"]["segments"]);
    assert_eq!((both.len(), segments.len()), (1, 8));
    for part in segments.chunks(4) {
        let [a, b, c] = [0, 1, 2].map(|k| point(&part[k]));
        assert!((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]) > 0.)
    }
}

#[test]
fn the_paint_meets_the_colors_by_the_documented_blend() {
    let blend = |name| mesh(json!({"colorBlend":name,"paint":{"color":[0,0,0,255]}}));
    assert_eq!(ops(&blend("src")), ["fill"]);
    let multiplied = blend("multiply");
    let [.., over, end] = &multiplied[..] else {
        panic!("a layer")
    };
    assert_eq!(over["paint"]["blend"], "multiply");
    assert_eq!(end["op"], "endLayer");
}

#[test]
fn texture_coordinates_place_the_shader_on_each_triangle() {
    let paint = json!({"alpha":0.5,"shader":{"kind":"image","image":{"asset":"a.png"}}});
    let commands = mesh(json!({"positions":[10,10,90,10,10,90],"colorBlend":"src",
        "textureCoordinates":[0,0,40,0,0,20],"paint":paint}));
    assert_eq!(
        ops(&commands),
        [
            "beginLayer",
            "save",
            "transform",
            "fill",
            "restore",
            "endLayer"
        ]
    );
    assert_eq!(commands[0]["opacity"], 0.5);
    same(&commands[2]["matrix"], json!([2, 0, 0, 4, 10, 10]));
    same(
        &commands[3]["path"]["segments"][1],
        json!({"kind":"line","x":40,"y":0}),
    );
    assert_eq!(commands[3]["paint"]["source"]["kind"], "image");
}

#[test]
fn what_a_sum_cannot_draw_is_reported_by_name() {
    says(
        &mesh(json!({"colors":["#ff000080","#00ff00","#0000ff"]})),
        "alpha",
    );
    says(
        &mesh(json!({"textureCoordinates":[0,0,1,0]})),
        "texture coordinate",
    );
    says(
        &mesh(json!({"indices":[0,1,3]})),
        "an index points past the vertices",
    );
    let piled = json!([10, 10, 90, 10, 50, 90, 20, 20, 80, 20, 50, 80]);
    says(
        &mesh(
            json!({"positions":piled,"colors":twice(&COLORS),"textureCoordinates":piled,
            "colorBlend":"src"}),
        ),
        "overlap",
    );
    // A strip's neighbours share an edge and do not overlap.
    let strip = mesh(
        json!({"mode":"triangleStrip","positions":[0,0,0,50,50,0,50,50],
        "colors":["#ff0000","#00ff00","#0000ff","#ffffff"]}),
    );
    same(
        &strip[0]["paint"]["source"]["triangles"],
        json!([[0, 1, 2], [3, 4, 5]]),
    );
}
