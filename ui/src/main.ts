import { mount } from "svelte";
import App from "./App.svelte";
import "./styles/0-base.css";
import "./styles/1-tokens.css";
import "./styles/2-parts.css";
import "./styles/3-frame.css";
import "./styles/4-music.css";
import "./styles/5-screens.css";
import "./styles/6-app.css";
import "./styles/7-side.css";
import "./styles/8-update.css";
import "./styles/9-friends.css";
import "./styles/11-letras.css";
import "./styles/12-vida.css";
import "./styles/13-ambientes.css";
import "./styles/10-movil.css";
import { phone } from "./lib/device";
import { startPhone } from "./movil/movil";

if (phone) startPhone();

mount(App, { target: document.getElementById("app")! });
