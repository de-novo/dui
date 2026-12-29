//! Keep tagged SDK font members and trait amounts distinct from JSON null.
use super::*;
const REF: &str = "\0fontMember";
fn member(item: Js, refs: Js) -> Js {
    let id = length(refs);
    append(refs, item);
    spread(item, object([(REF, numeric(f64::from(id)))]))
}
fn observe(args: Js, refs: Js) -> Outcome {
    let out = fresh();
    for k in args.fields() {
        let arg = get(args, k);
        let value = arg.field("value");
        let observed = member(arg, refs);
        if equal(tag(value)?, text("font")) {
            let fields = fresh();
            for key in value.fields() {
                define(fields, key, member(get(value, key), refs))
            }
            set(observed, text("value"), fields)
        }
        define(out, k, observed)
    }
    Ok(out)
}
fn traits(args: Js, attr: Js) -> Outcome {
    let attributes = args.field("attributes");
    let field = if truth(attr) {
        args.field("value")
    } else {
        attributes.field("value").field("traits")
    };
    if (truth(attr) && !equal(attr, text("traits"))) || !field.yes("value") {
        return Ok(args);
    }
    let mut values = field.field("value");
    for name in ["weight", "width"] {
        let item = values.field(name);
        let v = item.field("value");
        if is_array(v) || (is_number(v) && !finite(v)) {
            let n = single(port("number"), v)?;
            let change = spread(item, wrap(if finite(n) { n } else { NONE }));
            values = spread(values, object([(name, change)]))
        }
    }
    if equal(values, field.field("value")) {
        return Ok(args);
    }
    let changed = spread(field, wrap(values));
    if truth(attr) {
        return Ok(spread(args, wrap(changed)));
    }
    let data = spread(attributes.field("value"), object([("traits", changed)]));
    Ok(spread(
        args,
        object([("attributes", spread(attributes, wrap(data)))]),
    ))
}
pub(super) fn apply(make: Js, args: Js, context: Js) -> Outcome {
    let attr = context.field("attribute");
    let env = context.field("environment");
    let fields = if truth(attr) {
        let out = fresh();
        define(out, attr, args.field("value"));
        out
    } else {
        args.field("attributes").field("value")
    };
    let cascade = fields.field("cascadeList").field("value");
    let tags = fresh();
    for key in ["self", "descriptor", "font", "matrix"] {
        set(tags, text(key), tag(args.field(key).field("value"))?)
    }
    set(
        tags,
        text("attributeMatrix"),
        tag(fields.field("matrix").field("value"))?,
    );
    let list = if is_array(cascade) {
        let out = array();
        for item in entries(cascade) {
            append(out, tag(item)?)
        }
        out
    } else {
        NONE
    };
    set(tags, text("cascade"), list);
    let refs = array();
    let observed = traits(observe(args, refs)?, attr)?;
    let options = object([("set", context.field("set")), ("attribute", attr)]);
    let environment = object([
        ("fonts", env.field("fonts")),
        ("contentSize", env.field("contentSize")),
        ("displayScale", env.field("displayScale")),
    ]);
    let result = request(
        "font",
        object([
            ("make", make),
            ("args", observed),
            ("platform", context.field("platform")),
            ("tags", tags),
            ("options", options),
            ("environment", environment),
        ]),
    )?;
    if !truth(result) {
        return Ok(NONE);
    }
    if result.yes("reason") {
        return single(port("problem"), result.field("reason"));
    }
    if result.yes("absent") {
        return Ok(wrap(NONE));
    }
    if result.yes("original") {
        return Ok(wrap(args.field("self").field("value")));
    }
    if result.yes("unit") {
        return Ok(result);
    }
    let value = result.field("value");
    for k in value.fields() {
        let item = get(value, k);
        if own(item, text(REF)) {
            set(value, k, get(refs, item.field(REF)))
        }
    }
    pair(port("typed"), text("font"), value)
}
