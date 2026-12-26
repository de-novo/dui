use dui_native_map::{
    FactValue as F,
    content::parts::{self, Table},
    inputs::Inputs,
};
use serde::Deserialize;
use serde_json::{Result, to_vec};
use std::sync::LazyLock;

static TABLE: LazyLock<Result<Table>> = LazyLock::new(Table::load);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Parts {
    Split,
    Composed,
    Select,
    Apply,
    Shown,
    Children,
}

impl Parts {
    pub fn reply(self, input: &F, db: &Inputs) -> Result<Vec<u8>> {
        let table = TABLE
            .as_ref()
            .map_err(<serde_json::Error as serde::de::Error>::custom)?;
        match self {
            Self::Split => to_vec(&table.split(input)),
            Self::Composed => to_vec(&table.composed(input)),
            Self::Select => {
                let bundled = input
                    .at("facts")
                    .items()
                    .iter()
                    .map(|fact| {
                        db.expand(std::slice::from_ref(fact))
                            .iter()
                            .any(|f| f.string("on").is_some_and(|s| !s.is_empty()))
                    })
                    .collect::<Vec<_>>();
                to_vec(&table.select(input, &bundled))
            }
            Self::Apply => to_vec(&table.apply(input)),
            Self::Shown => to_vec(&parts::shown(table, input)),
            Self::Children => to_vec(&parts::children(input)),
        }
    }
}
