//! Resource APIs on detached elements and in-memory values only.
use crate::{call, construct, get, json_value, record, set, unavailable_with_value};
use js_sys::{Array, Object, Reflect, global};
use serde_json::{Map, Value, json};
use wasm_bindgen::JsValue;

type Observation = Result<Value, JsValue>;

pub fn run(cases: &mut Map<String, Value>) {
    record(
        cases,
        "media.empty-buffered-start",
        detached("video", buffered_start),
    );
    record(
        cases,
        "media.invalid-volume",
        detached("video", invalid_volume),
    );
    record(cases, "file.relative-path", relative_path());
    record(cases, "url.object-lifecycle", object_lifecycle());
    record(cases, "request.inherited-method", inherited_method());
    record(
        cases,
        "canvas.same-width-reset",
        canvas(|c, x| same_width_reset(c, x, false)),
    );
    record(
        cases,
        "canvas.same-width-attribute",
        canvas(|c, x| same_width_reset(c, x, true)),
    );
    record(cases, "canvas.negative-arc", canvas(negative_arc));
    record(cases, "canvas.pixel-readback", canvas(pixel_readback));
}

fn unavailable(api: &str) -> Observation {
    Ok(json!({"unavailable":api}))
}

fn detached(tag: &str, test: impl FnOnce(&JsValue) -> Observation) -> Observation {
    let document = get(&global(), "document")?;
    if !document.is_object() {
        return unavailable_with_value("document", &document);
    }
    let element = call(&document, "createElement", &[tag.into()])?;
    if !element.is_object() {
        return unavailable_with_value("Document.createElement", &element);
    }
    test(&element)
}

fn buffered_start(video: &JsValue) -> Observation {
    let ranges = get(video, "buffered")?;
    if !ranges.is_object() {
        return unavailable_with_value("HTMLMediaElement.buffered", &ranges);
    }
    json_value(&call(&ranges, "start", &[0.into()])?)
}

fn invalid_volume(video: &JsValue) -> Observation {
    if !Reflect::has(video, &"volume".into())? {
        return unavailable("HTMLMediaElement.volume");
    }
    set(video, "volume", &0.5.into())?;
    let before = get(video, "volume")?;
    let exception = match set(video, "volume", &2.into()) {
        Ok(()) => JsValue::NULL,
        Err(e) if !e.is_object() => return unavailable_with_value("HTMLMediaElement.volume", &e),
        Err(e) => get(&e, "name")?,
    };
    json_value(&Array::of3(&before, &exception, &get(video, "volume")?))
}

fn relative_path() -> Observation {
    let file = construct("File", &[Array::new().into(), "example.txt".into()])?;
    if !Reflect::has(&file, &"webkitRelativePath".into())? {
        return unavailable("File.webkitRelativePath");
    }
    json_value(&get(&file, "webkitRelativePath")?)
}

fn object_lifecycle() -> Observation {
    let url = get(&global(), "URL")?;
    if !url.is_function() {
        return unavailable_with_value("URL", &url);
    }
    // Verify that cleanup is possible before allocating an object URL.
    let revoke = get(&url, "revokeObjectURL")?;
    if !revoke.is_function() {
        return unavailable_with_value("URL.revokeObjectURL", &revoke);
    }
    let address = call(&url, "createObjectURL", &[construct("Blob", &[])?])?;
    // Never record the nondeterministic URL or load it.
    let Some(url_text) = address.as_string() else {
        return unavailable_with_value("URL.createObjectURL", &address);
    };
    let first = call(&url, "revokeObjectURL", std::slice::from_ref(&address))?;
    let second = call(&url, "revokeObjectURL", &[address])?;
    Ok(json!([
        url_text.starts_with("blob:"),
        json_value(&first)?,
        json_value(&second)?
    ]))
}

fn inherited_method() -> Observation {
    let prototype = Object::new();
    set(&prototype, "method", &"POST".into())?;
    set(&prototype, "body", &"x".into())?;
    let object = get(&global(), "Object")?;
    if !object.is_function() {
        return unavailable_with_value("Object", &object);
    }
    let init = call(&object, "create", &[prototype.into()])?;
    if !init.is_object() {
        return unavailable_with_value("Object.create", &init);
    }
    let request = construct("Request", &["https://example.invalid/".into(), init])?;
    if !Reflect::has(&request, &"method".into())? {
        return unavailable("Request.method");
    }
    json_value(&get(&request, "method")?)
}

fn canvas(test: fn(&JsValue, &JsValue) -> Observation) -> Observation {
    detached("canvas", |canvas| {
        let context = call(canvas, "getContext", &["2d".into()])?;
        if !context.is_object() {
            return unavailable_with_value("CanvasRenderingContext2D", &context);
        }
        test(canvas, &context)
    })
}

fn same_width_reset(canvas: &JsValue, context: &JsValue, attribute: bool) -> Observation {
    let width = get(canvas, "width")?;
    if !width
        .as_f64()
        .is_some_and(|n| !n.is_sign_negative() && n.fract() == 0.0 && n <= f64::from(u32::MAX))
    {
        return unavailable_with_value("HTMLCanvasElement.width", &width);
    }
    if !Reflect::has(context, &"lineWidth".into())? {
        return unavailable("CanvasRenderingContext2D.lineWidth");
    }
    set(context, "lineWidth", &7.into())?;
    let before = get(context, "lineWidth")?;
    if attribute {
        call(canvas, "setAttribute", &["width".into(), width])?;
    } else {
        set(canvas, "width", &width)?;
    }
    json_value(&Array::of2(&before, &get(context, "lineWidth")?))
}

fn negative_arc(_: &JsValue, context: &JsValue) -> Observation {
    let result = call(
        context,
        "arc",
        &[0.into(), 0.into(), (-1).into(), 0.into(), 1.into()],
    )?;
    json_value(&result)
}

fn pixel_readback(_: &JsValue, context: &JsValue) -> Observation {
    if !Reflect::has(context, &"fillStyle".into())? {
        return unavailable("CanvasRenderingContext2D.fillStyle");
    }
    set(context, "fillStyle", &"#ff0000".into())?;
    let rect = [0.into(), 0.into(), 1.into(), 1.into()];
    call(context, "fillRect", &rect)?;
    let image = call(context, "getImageData", &rect)?;
    if !image.is_object() {
        return unavailable_with_value("ImageData", &image);
    }
    let rgba = get(&image, "data")?;
    if !rgba.is_object() {
        return unavailable_with_value("ImageData.data", &rgba);
    }
    json_value(&Array::of4(
        &get(&rgba, "0")?,
        &get(&rgba, "1")?,
        &get(&rgba, "2")?,
        &get(&rgba, "3")?,
    ))
}
