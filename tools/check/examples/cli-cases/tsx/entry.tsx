import React from "react";
import {createRoot} from "react-dom/client";
import {flushSync} from "react-dom";
import {App} from "./App";
flushSync(()=>createRoot(document.querySelector("#app")).render(<App/>));
document.querySelector("#responsive").textContent=[innerWidth,getComputedStyle(document.querySelector("main")).paddingTop].join(",");
const props=$PROPERTIES;
document.querySelector("output").textContent=JSON.stringify([...document.querySelectorAll("main div")].map(el=>props.map(p=>getComputedStyle(el).getPropertyValue(p))));
