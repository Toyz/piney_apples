import { app } from "@toyz/loom";
import { LoomRouter, LoomOutlet } from "@toyz/loom/router";
import { t } from "./tokens";
import "./global.css";
import "./desktop/desktop";
import "./apps/world";
import "./apps/mailer";
import "./apps/news";
import "./apps/accessory";
import "./apps/verification";
import "./apps/data-app";
import "./apps/modding";

// Ensure <loom-outlet> is referenced and registered before app.start().
void LoomOutlet;

// Palette CSS custom properties on :root.
document.adoptedStyleSheets = [...document.adoptedStyleSheets, t.$sheetFor(":root")];

// Clean path history routing: /, /world, /mailer, /news, /accessory, /audio, /data/:vol, /modding/:page.
app.use(new LoomRouter({ mode: "history" }));
app.start();
