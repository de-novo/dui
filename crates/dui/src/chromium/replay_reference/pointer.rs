//! Independent device input at coordinates reported by the browser. Compare
//! the client's own observations, never the synthetic event report to itself.
use super::{Browser, Reference, Result, Value, client, executable, json};

impl Reference<'_> {
    fn point(&mut self, id: &str) -> Result<[i32; 2]> {
        let node = self.node(&format!("#{id}"))?;
        let model = self.call("DOM.getBoxModel", json!({"nodeId":node}))?;
        let edge = |n: usize| model["model"]["border"][n].as_f64().ok_or("missing box");
        Ok([
            edge(0)?.midpoint(edge(4)?).floor() as i32,
            edge(1)?.midpoint(edge(5)?).floor() as i32,
        ])
    }
    fn pointer(&mut self, event: &str, [x, y]: [i32; 2], held: bool) -> Result<()> {
        let down = event == "mousePressed" || held;
        self.call("Input.dispatchMouseEvent",json!({"type":event,"x":x,"y":y,"button":if down||event=="mouseReleased"{"left"}else{"none"},"buttons":i32::from(down),"clickCount":i32::from(event!="mouseMoved")}))?;
        Ok(())
    }
    fn contact(&mut self, [x, y]: [i32; 2], end: &str) -> Result<()> {
        self.call(
            "Input.dispatchTouchEvent",
            json!({"type":"touchStart","touchPoints":[{"x":x,"y":y,"id":1}]}),
        )?;
        self.call(
            "Input.dispatchTouchEvent",
            json!({"type":end,"touchPoints":[]}),
        )?;
        Ok(())
    }
    fn paint(&mut self) -> Result<()> {
        self.browser.evaluate_async(&self.session,"new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(()=>resolve(true))))")?;
        Ok(())
    }
}

#[test]
#[ignore = "requires opt-in device input in Chromium"]
fn native_pointer() -> Result<()> {
    let fixture = client("pointer")?;
    let expected: Value = serde_json::from_str(include_str!(
        "../../../../../fixtures/state-replay/pointer-expected.json"
    ))?;
    let profile = tempfile::tempdir()?;
    let mut browser = Browser::local(&executable(), profile.path(), 0)?;
    for (width, height) in [(390, 844), (1440, 920)] {
        let mut page = Reference::open(&mut browser, &fixture, width, height)?;
        let menu = page.point("menu")?;
        let handle = page.point("handle")?;
        let drag = page.point("drag")?;
        let drop = page.point("drop")?;
        let tap = page.point("tap")?;
        let [x, y] = page.point("scroll")?;
        page.pointer("mouseMoved", menu, false)?;
        let opened = page.node("#extra")?;
        page.call("DOM.getBoxModel", json!({"nodeId":opened}))?;
        page.pointer("mouseMoved", handle, false)?;
        page.pointer("mousePressed", handle, false)?;
        page.pointer("mouseMoved", drop, true)?;
        page.pointer("mouseReleased", drop, false)?;
        page.call(
            "Emulation.setTouchEmulationEnabled",
            json!({"enabled":true,"maxTouchPoints":1}),
        )?;
        page.contact(handle, "touchCancel")?;
        page.pointer("mouseMoved", drag, false)?;
        page.pointer("mousePressed", drag, false)?;
        for i in 1..=4 {
            page.pointer(
                "mouseMoved",
                [drag[0], drag[1] + (drop[1] - drag[1]) * i / 4],
                true,
            )?;
        }
        page.pointer("mouseReleased", drop, false)?;
        page.paint()?;
        page.contact(tap, "touchEnd")?;
        page.call(
            "Input.dispatchMouseEvent",
            json!({"type":"mouseWheel","x":x,"y":y,"deltaX":0,"deltaY":48}),
        )?;
        page.paint()?;
        let scroll = page
            .browser
            .evaluate(&page.session, "document.getElementById('scroll').scrollTop")?;
        page.call(
            "Emulation.setDeviceMetricsOverride",
            json!({"width":640,"height":720,"deviceScaleFactor":1,"mobile":false}),
        )?;
        page.paint()?;
        page.click("#next", 0)?;
        let observed = json!({"events":page.text("events")?,"text":page.text("result")?,"scroll":scroll,"points":[menu,handle,drag,drop,tap,[x,y]]});
        eprintln!("{width}x{height} {observed}");
        assert_eq!(observed, expected);
    }
    Ok(())
}
