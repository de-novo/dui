import assert from "node:assert/strict";
import test from "node:test";
import { evaluateInDocument } from "../test-support/run-worker.mjs";

test("computed opacity follows the virtual clock without changing inline style", () => {
  assert.deepEqual(evaluateInDocument(`
    const el = document.body;
    el.style.opacity = '0.8';
    const style = getComputedStyle(el);
    const anim = el.animate([{opacity:0},{opacity:'60%',offset:0.25},{opacity:1}],{duration:400,delay:100,fill:'forwards'});
    const values = [style.opacity];
    await new Promise(resolve => setTimeout(resolve, 200));
    values.push(style.opacity, getComputedStyle(el).getPropertyValue('opacity'), el.style.opacity);
    await new Promise(resolve => setTimeout(resolve, 150));
    values.push(style.opacity);
    anim.finish();
    values.push(style.opacity);
    anim.cancel();
    return [...values, style.opacity];
  `), ["0.8", "0.6", "0.6", "0.8", "0.8", "1", "0.8"]);
});

test("alternate progress and important declarations keep their precedence", () => {
  assert.deepEqual(evaluateInDocument(`
    const el = document.body;
    const anim = el.animate({opacity:[0,1]}, {duration:100,iterations:2,direction:'alternate',fill:'both'});
    await new Promise(resolve => setTimeout(resolve, 125));
    const values = [getComputedStyle(el).opacity];
    el.style.setProperty('opacity','0.2','important');
    values.push(getComputedStyle(el).opacity);
    el.style.removeProperty('opacity');
    anim.finish();
    return [...values, getComputedStyle(el).opacity];
  `), ["0.75", "0.2", "0"]);
});

test("unsupported composition, easing and competing animations preserve the base style", () => {
  assert.deepEqual(evaluateInDocument(`
    const el = document.body;
    el.style.opacity = '0.3';
    const frames = {opacity:[0,1]};
    const read = () => getComputedStyle(el).opacity;
    const values = [];
    for (const options of [{composite:'add'}, {easing:'ease'}]) {
      const animation = el.animate(frames, {duration:200, ...options});
      values.push(read());
      animation.cancel();
    }
    const a = el.animate(frames, 200);
    const b = el.animate(frames, 200);
    values.push(read());
    b.cancel();
    values.push(read());
    a.cancel();
    return values;
  `), ["0.3", "0.3", "0.3", "0"]);
});
