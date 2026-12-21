//! Deterministic schema-v1 archive fixture. Keep the repeated declarations here
//! instead of checking in 40 copies of the same location and style metadata.
use serde_json::{Value, json};

const CITIES: [(&str, &str, &str); 8] = [
    ("Lisbon", "#ed724a", "#ffdf99"),
    ("Osaka", "#6d60ba", "#edbdde"),
    ("Cairo", "#ce8c31", "#ffe4a2"),
    ("Seoul", "#307e71", "#bbe1b5"),
    ("Berlin", "#496dc4", "#b7dafa"),
    ("Kyoto", "#c34c65", "#ffd5bd"),
    ("Athens", "#298798", "#bbe5df"),
    ("Oslo", "#6052a6", "#c9c8fa"),
];

struct Page {
    id: usize,
    location: Value,
}

impl Page {
    fn node(&self, name: &str, style: Value, children: Vec<Value>) -> Value {
        let declarations: Vec<_> = style.as_object().into_iter().flatten().map(|(property, v)| {
            let value = match v {
                Value::Number(_) if property == "fontWeight" => json!({"kind":"number","value":v}),
                Value::Number(_) => json!({"kind":"length","value":v,"unit":"px"}),
                Value::String(s) if s.starts_with('#') => json!({"kind":"color","value":v}),
                Value::Null | Value::Bool(_) | Value::String(_) | Value::Array(_) | Value::Object(_) => json!({"kind":"keyword","value":v}),
            };
            json!({"property":property,"value":value,"from":{"syntax":"inline","text":"fixture","location":self.location}})
        }).collect();
        json!({"kind":"element","id":format!("node:{}-{name}",self.id),"tag":"div",
            "location":self.location,"role":"container","style":declarations,"children":children})
    }

    fn label(&self, name: &str, text: &str, size: i32, color: &str) -> Value {
        let part = if name == "pass" {
            json!({"kind":"slot","slot":format!("slot:{}",self.id)})
        } else {
            json!({"kind":"literal","value":text})
        };
        self.node(name, json!({"fontSize":size,"fontWeight":700,"color":color}),vec![
            json!({"kind":"text","id":format!("node:{}-{name}-text",self.id),"parts":[part],"location":self.location})
        ])
    }
}

pub fn demo() -> String {
    let mut screens = vec![];
    let mut components = vec![];
    let mut edges = vec![];
    for (city_index, (city, ink, paper)) in CITIES.iter().enumerate() {
        for (step, title) in ["Explore", "Museums", "Visit", "Tickets", "Wallet"]
            .iter()
            .enumerate()
        {
            let display = match *city {
                "Seoul" => "서울",
                "Kyoto" => "京都",
                "Osaka" => "大阪",
                _ => city,
            };
            let id = city_index * 5 + step;
            let location =
                json!({"file":"Guide.tsx","line":id+1,"column":1,"start":id*2,"end":id*2+1});
            let page = Page {
                id,
                location: location.clone(),
            };
            let skyline = (0..5)
                .map(|i| {
                    page.node(
                        &format!("arch{i}"),
                        json!({
                            "width":56,"height":52+((id*7+i*3)%8)*14,"background":if i%2==0 {ink} else {&"#202536"},
                            "borderRadius":28
                        }),
                        vec![],
                    )
                })
                .collect();
            let notes_branch = json!({
                "kind":"branch",
                "id":format!("branch:{id}-notes"),
                "on":{"kind":"slot","slot":format!("slot:{id}-open")},
                "location":location,
                "arms":[
                    {
                        "when":{"truthy":true},
                        "children":[
                            page.node("notes", json!({
                                "background":paper,"borderRadius":10,"paddingTop":10,"paddingBottom":10,
                                "paddingStart":14,"paddingEnd":14,"display":"flex","direction":"column","gap":4
                            }), vec![
                                page.label("notes-title","Route notes open · Offline schedule",14,"#202536")
                            ])
                        ]
                    },
                    {"when":"otherwise","children":[]}
                ]
            });
            let list_id = format!("list:{id}-stops");
            let stops_list = page.node(
                "stops",
                json!({"display":"flex","direction":"column","gap":8}),
                vec![json!({
                    "kind":"list",
                    "id":list_id,
                    "source":{"kind":"slot","slot":format!("slot:{id}-stops")},
                    "item":"stop",
                    "itemType":{"kind":"object","schema":"schema:Stop"},
                    "location":location,
                    "children":[
                        page.node("stop-row", json!({
                            "display":"flex","direction":"row","justifyContent":"spaceBetween",
                            "alignItems":"center","background":"#f4efe2","borderRadius":8,
                            "paddingTop":8,"paddingBottom":8,"paddingStart":12,"paddingEnd":12
                        }), vec![
                            json!({"kind":"element","id":format!("node:{id}-stop-title"),"tag":"div","location":location,"role":"container",
                                "style":[
                                    {"property":"fontSize","value":{"kind":"length","value":14,"unit":"px"},"from":{"syntax":"inline","text":"fixture","location":location}},
                                    {"property":"fontWeight","value":{"kind":"number","value":600},"from":{"syntax":"inline","text":"fixture","location":location}},
                                    {"property":"color","value":{"kind":"color","value":"#202536"},"from":{"syntax":"inline","text":"fixture","location":location}}
                                ],
                                "children":[{"kind":"text","id":format!("node:{id}-stop-title-text"),"parts":[{"kind":"item","list":list_id,"path":["title"]}],"location":location}]}),
                            json!({"kind":"element","id":format!("node:{id}-stop-zone"),"tag":"div","location":location,"role":"container",
                                "style":[
                                    {"property":"fontSize","value":{"kind":"length","value":12,"unit":"px"},"from":{"syntax":"inline","text":"fixture","location":location}},
                                    {"property":"color","value":{"kind":"color","value":ink},"from":{"syntax":"inline","text":"fixture","location":location}}
                                ],
                                "children":[{"kind":"text","id":format!("node:{id}-stop-zone-text"),"parts":[{"kind":"item","list":list_id,"path":["zone"]}],"location":location}]})
                        ])
                    ]
                })],
            );
            let root = page.node("root",json!({"display":"flex","direction":"column","gap":14,
                "boxSizing":"border-box","paddingTop":32,"paddingStart":30,"paddingEnd":30,"height":844,"background":"#fffaf0"}),vec![
                page.label("brand",&format!("CITY GUIDE    /    0{}",step+1),19,ink),
                page.label("city",display,56,"#202536"),
                page.node("poster",json!({"height":186,"background":paper,"display":"flex","direction":"row",
                    "alignItems":"center","justifyContent":"center","gap":6,"borderRadius":16}),skyline),
                page.label("title",title,34,"#202536"),
                page.label("pass","",22,ink),
                page.node("button",json!({"height":56,"boxSizing":"border-box","background":"#202536","borderRadius":12,
                    "paddingTop":14,"paddingStart":20}),vec![page.label("action",if step==4 {"Show pass"} else {"Continue"},20,"#ffffff")]),
                notes_branch,
                stops_list
            ]);
            let component = format!("component:{id:02}");
            screens.push(json!({"id":format!("screen:{id:02}"),"name":format!("{display} {title}"),
                "route":format!("/{city}/{title}").to_lowercase(),"component":component,"origin":"syntax","location":location}));
            components.push(json!({"id":component,"name":format!("{city}{title}"),"location":location,"root":root,
                "slots":[
                    {"id":format!("slot:{id}"),"name":"Pass","kind":"local","origin":"syntax","location":location,
                     "type":{"kind":"enum","values":["Day pass","Weekend pass","Week pass"]},"initial":{"kind":"literal","value":"Day pass"}},
                    {"id":format!("slot:{id}-open"),"name":"isOpen","kind":"local","origin":"syntax","location":location,
                     "type":{"kind":"boolean"},"initial":{"kind":"literal","value":false}},
                    {"id":format!("slot:{id}-stops"),"name":"stops","kind":"prop","origin":"syntax","location":location,
                     "type":{"kind":"array","item":{"kind":"object","schema":"schema:Stop"}}}
                ]}));
            if step < 4 {
                edges.push(json!({"id":format!("edge:{id:02}"),"from":format!("node:{id}-button"),"kind":"link",
                    "to":{"kind":"screen","screen":format!("screen:{:02}",id+1)},"origin":"syntax","location":location}));
            }
        }
    }
    let schema_loc = json!({"file":"Guide.tsx","line":1,"column":1,"start":0,"end":1});
    let item_schemas = json!([{
        "id":"schema:Stop",
        "name":"Stop",
        "origin":"syntax",
        "location":schema_loc,
        "fields":[
            {"name":"title","type":{"kind":"string"},"optional":false},
            {"name":"zone","type":{"kind":"enum","values":["Center","Old Town","Harbor"]},"optional":false}
        ]
    }]);
    json!({"schemaVersion":1,"extractor":{"name":"dui-map-fixture","version":"0.1.0"},
        "files":[{"path":"Guide.tsx","language":"typescript","sha256":"0".repeat(64)}],
        "screens":screens,"components":components,"edges":edges,"itemSchemas":item_schemas})
    .to_string()
}
