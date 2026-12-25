// Tool requests are closed over the supplied locale facts. Collect a
// batch of missing ICU operations instead of invoking the host from Rust.
use dui_native_map::{
    FactValue as F,
    content::widgets::calendar::{self, Locale, date, entered, values},
};
use serde::Deserialize;
use serde_json::{Result, to_vec};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Calendar {
    Date,
    Entered,
    Parts,
    Checked,
    Facts,
    Control,
}

impl Calendar {
    pub fn reply(self, v: &F) -> Result<Vec<u8>> {
        let given = v.at("given");
        let control = v.at("control");
        let tag = match self {
            Self::Control => given.string("locale"),
            Self::Facts => control.string("locale"),
            Self::Date | Self::Entered | Self::Parts | Self::Checked => None,
        }
        .unwrap_or("en-US")
        .replace('_', "-");
        let locale = Locale::new(&tag, v.at("answers"));
        let key = v.string("key").unwrap_or_default();
        let value = v.at("value");
        let out = match self {
            Self::Date => date::parse(value, v.string("zone").unwrap_or("UTC"), &locale)
                .map(date::Date::value),
            Self::Entered => {
                entered::date_in(value.text().unwrap_or_default(), v.at("parts").items())
                    .map(date::Date::value)
            }
            Self::Parts => Some(values::parts(key, value)),
            Self::Checked => {
                let parts = values::parts(key, value);
                values::valid(&parts, &locale).then_some(parts)
            }
            Self::Facts => calendar::facts(control, values::proof(given, &locale), &locale),
            Self::Control => calendar::facts(control, values::parse(given, &locale), &locale),
        };
        to_vec(&locale.finish(out))
    }
}
