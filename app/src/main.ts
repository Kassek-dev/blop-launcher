import { mount } from "svelte";
import App from "./App.svelte";
import "./lib/design/fonts.css";
import "./lib/design/tokens.css";
import "./lib/design/base.css";
import "./lib/design/components.css";

export default mount(App, { target: document.getElementById("app")! });
