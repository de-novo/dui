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
            let skyline = (0..5).map(|i| page.node(&format!("arch{i}"),json!({
                "width":56,"height":90+((id*7+i*3)%8)*26,"background":if i%2==0 {ink} else {&"#202536"},
                "borderRadius":28
            }),vec![])).collect();
            let root = page.node("root",json!({"display":"flex","direction":"column","gap":22,
                "boxSizing":"border-box","paddingTop":36,"paddingStart":30,"paddingEnd":30,"height":844,"background":"#fffaf0"}),vec![
                page.label("brand",&format!("CITY GUIDE    /    0{}",step+1),19,ink),
                page.label("city",display,56,"#202536"),
                page.node("poster",json!({"height":326,"background":paper,"display":"flex","direction":"row",
                    "alignItems":"center","justifyContent":"center","gap":6,"borderRadius":16}),skyline),
                page.label("title",title,38,"#202536"),
                page.label("pass","",24,ink),
                page.node("button",json!({"height":74,"boxSizing":"border-box","background":"#202536","borderRadius":12,
                    "paddingTop":19,"paddingStart":24}),vec![page.label("action",if step==4 {"Show pass"} else {"Continue"},24,"#ffffff")])
            ]);
            let component = format!("component:{id:02}");
            screens.push(json!({"id":format!("screen:{id:02}"),"name":format!("{display} {title}"),
                "route":format!("/{city}/{title}").to_lowercase(),"component":component,"origin":"syntax","location":location}));
            components.push(json!({"id":component,"name":format!("{city}{title}"),"location":location,"root":root,
                "slots":[{"id":format!("slot:{id}"),"name":"Pass","kind":"local","origin":"syntax","location":location,
                "type":{"kind":"enum","values":["Day pass","Weekend pass","Week pass"]},"initial":{"kind":"literal","value":"Day pass"}}]}));
            if step < 4 {
                edges.push(json!({"id":format!("edge:{id:02}"),"from":format!("node:{id}-button"),"kind":"link",
                    "to":{"kind":"screen","screen":format!("screen:{:02}",id+1)},"origin":"syntax","location":location}));
            }
        }
    }
    json!({"schemaVersion":1,"extractor":{"name":"dui-map-fixture","version":"0.1.0"},
        "files":[{"path":"Guide.tsx","language":"typescript","sha256":"0".repeat(64)}],
        "screens":screens,"components":components,"edges":edges})
    .to_string()
}
