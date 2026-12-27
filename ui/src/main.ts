import "./styles/global.css";
import { mount } from "svelte";
import App from "./App.svelte";
import Helper from "./Helper.svelte";

// La petite fenêtre d'aide ouvre la même page, avec cette ancre.
const app = mount(location.hash === "#aide" ? Helper : App, { target: document.getElementById("app")! });

export default app;
