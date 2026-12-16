import { normalize, check } from "./data.js";
import { readFileSync, writeFileSync, renameSync } from "node:fs";
const target = "public/releases.json";
async function get(path = "") {
  const headers = { Accept: "application/vnd.github+json" };
  if (process.env.GH_TOKEN)
    headers.Authorization = "Bearer " + process.env.GH_TOKEN;
  const res = await fetch(
    "https://api.github.com/repositories/1493257537" + path,
    { headers, signal: AbortSignal.timeout(25000) },
  );
  if (!res.ok) throw Error("GitHub " + res.status);
  return res.json();
}
let data;
try {
  const info = await get();
  const rows = [];
  for (let page = 1; ; page++) {
    const part = await get("/releases?per_page=100&page=" + page);
    if (!Array.isArray(part)) throw Error("Invalid page");
    rows.push(...part);
    if (part.length < 100) break;
  }
  data = normalize(info.stargazers_count, rows);
} catch (e) {
  console.warn("::warning::Using last known release data. " + e.message);
  for (const path of [target, "previous.json"]) {
    try {
      const copy = check(JSON.parse(readFileSync(path, "utf8")));
      if (!data || Date.parse(copy.updated) > Date.parse(data.updated))
        data = copy;
    } catch {}
  }
}
writeFileSync(target + ".tmp", JSON.stringify(data ?? null));
renameSync(target + ".tmp", target);
