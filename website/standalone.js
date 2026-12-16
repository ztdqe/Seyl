import { build } from "vite";
import { readFileSync, writeFileSync, mkdirSync } from "node:fs";
const snapshot = readFileSync("public/releases.json", "utf8");
const result = await build({
  plugins: [
    {
      name: "snapshot",
      enforce: "pre",
      transform(code, id) {
        if (id.endsWith("/main.js"))
          return code.replace(
            /fetch\(import\.meta\.env\.BASE_URL[\s\S]*?\.then\(check\)/,
            "Promise.resolve(" +
              JSON.stringify(JSON.parse(snapshot)) +
              ").then(check)",
          );
      },
    },
  ],
  build: {
    write: false,
    assetsInlineLimit: 1000000,
    rollupOptions: { output: { inlineDynamicImports: true } },
  },
});
const files = result.output;
let html = files.find((f) => f.fileName === "index.html").source;
const js = files.find((f) => f.type === "chunk").code;
const css = files.find((f) => f.fileName.endsWith(".css")).source;
html = html
  .replace(/<script type="module"[^>]*><\/script>/, "")
  .replace(/<link rel="stylesheet"[^>]*>/, () => "<style>" + css + "</style>")
  .replace(
    "</body>",
    () =>
      '<script type="module">' +
      js.replace(/<\/script/gi, "<\\/script") +
      "</script></body>",
  );
for (const [name, type] of Object.entries({
  "seyl.png": "image/png",
  "seyl.ico": "image/x-icon",
  "seyl.svg": "image/svg+xml",
  "apple-touch-icon.png": "image/png",
  "logo.png": "image/png",
  "wave.svg": "image/svg+xml",
  "browser.webp": "image/webp",
  "seyl-windows.webp": "image/webp",
})) {
  html = html.replaceAll(
    "/Seyl/" + name,
    "data:" +
      type +
      ";base64," +
      readFileSync("public/" + name).toString("base64"),
  );
}
mkdirSync("offline", { recursive: true });
writeFileSync("offline/ZBrowser-Preview.html", html);
