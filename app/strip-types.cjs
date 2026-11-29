// 「[Opus 5.5] TypeScript on stdin as the JavaScript a page imports: node takes the types out, and an import of」
// 「[Opus 5.5] ./error is ./error.js beside it, which a browser can resolve (app/sacred-error.sh).」
const src = require("node:fs").readFileSync(0, "utf8");
const js = require("node:module").stripTypeScriptTypes(src, { mode: "transform" });
process.stdout.write(js.replaceAll('from "./error"', 'from "./error.js"'));
