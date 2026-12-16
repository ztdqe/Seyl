export const repo = "https://github.com/ztdqe/Seyl",
  releases = "https://github.com/ztdqe/ZBrowser/releases";
const count = (n) => Number.isSafeInteger(n) && n >= 0;
const win =
  /^z[-_ ]?browser[-_. ](?:v?[0-9][a-z0-9.-]*[-_ ])?win(?:dows)?[-_ ](?:x64|amd64|x86_64)(?:[-_. ](?:portable|v?[0-9][a-z0-9.-]*))*\.zip$/i;
function downloadUrl(a) {
  if (
    !a ||
    !count(a.size) ||
    !a.size ||
    !count(a.download_count) ||
    typeof a.name !== "string" ||
    !win.test(a.name) ||
    /source|debug|symbols|arm64|\.sig/i.test(a.name) ||
    typeof a.browser_download_url !== "string"
  )
    return null;
  const raw = a.browser_download_url;
  const m = /^https:\/\/github\.com\/ztdqe\/(?:ZBrowser|Seyl)\/releases\/download\/([^/?#\s]+)\/([^/?#\s]+)$/.exec(raw);
  if (!m || /[\\\x00- \x7f]/.test(raw)) return null;
  try {
    const tag = decodeURIComponent(m[1]);
    if (tag === "." || tag === ".." || /[\/\\\x00- \x7f]/.test(tag) ||
        decodeURIComponent(m[2]) !== a.name) return null;
    const url = new URL(raw);
    if (url.protocol !== "https:" || url.hostname !== "github.com" ||
        url.port || url.username || url.password || url.search || url.hash) return null;
    return releases + "/download/" + m[1] + "/" + m[2];
  } catch {
    return null;
  }
}
export function normalize(stars, list) {
  const rows = list
    .filter((r) => !r.draft && r.published_at)
    .sort((a, b) => Date.parse(b.published_at) - Date.parse(a.published_at))
    .map((r) => {
      const file = r.assets.find((a) => a.state === "uploaded" && downloadUrl(a));
      return {
        tag: r.tag_name,
        beta: r.prerelease,
        date: r.published_at,
        body: r.body || "",
        file: file
          ? {
              name: file.name,
              size: file.size,
              download_count: file.download_count,
              browser_download_url: downloadUrl(file),
            }
          : null,
      };
    });
  return check({ stars, rows, updated: new Date().toISOString() });
}
export function check(data) {
  if (
    !count(data.stars) ||
    !Number.isFinite(Date.parse(data.updated)) ||
    !Array.isArray(data.rows) ||
    !data.rows.every(
      (r) =>
        typeof r.tag === "string" &&
        r.tag &&
        typeof r.beta === "boolean" &&
        Number.isFinite(Date.parse(r.date)) &&
        typeof r.body === "string" &&
        (r.file === null || downloadUrl(r.file)),
    )
  )
    throw Error("Invalid release data");
  return data;
}
