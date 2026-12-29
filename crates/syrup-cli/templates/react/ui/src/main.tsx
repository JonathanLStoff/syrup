import { createRoot } from "react-dom/client";
import { App } from "./App";
import "./syrup-ui.js";
import "./style.css";

const root = createRoot(document.getElementById("root")!);
root.render(window.syrup ? <App /> : <p>Open this page inside the plugin.</p>);
