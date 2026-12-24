// Fonts are bundled (OFL), so the app makes no requests to font services.
import "@fontsource/figtree/latin-400.css";
import "@fontsource/figtree/latin-500.css";
import "@fontsource/figtree/latin-600.css";
import "@fontsource/figtree/latin-700.css";
import "@fontsource/figtree/latin-800.css";
import "@fontsource-variable/fraunces/opsz.css";

// Design system: single source of truth in design/system/ (see design-system.md).
import "../../design/system/tokens.css";
import "../../design/system/components.css";
import "./app.css";

import { mount } from "svelte";
import App from "./App.svelte";
import { app } from "./lib/app.svelte";
import { followPixelRatio } from "./lib/board/size";
import { settings } from "./lib/settings.svelte";

followPixelRatio();
await settings.load();
app.begin(settings.value.ui.start);
mount(App, { target: document.getElementById("app")! });
