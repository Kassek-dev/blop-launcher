import { mount } from "svelte";
import App from "./App.svelte";
import "./fonts.css";
import "../../../app/src/lib/design/tokens.css";
import "../../../app/src/lib/design/components.css";
import "./panel.css";

if ("serviceWorker" in navigator && location.protocol === "https:") {
  navigator.serviceWorker.register("/sw.js").catch(() => {});
}

export default mount(App, { target: document.getElementById("app")! });
