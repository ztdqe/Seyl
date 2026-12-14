export const repo = "https://github.com/ztdqe/ZBrowser",
  releases = repo + "/releases";
const count = (n) => Number.isSafeInteger(n) && n >= 0;
const win =
  /^z[-_ ]?browser[-_. ](?:v?[0-9][a-z0-9.-]*[-_ ])?win(?:dows)?[-_ ](?:x64|amd64|x86_64)(?:[-_. ](?:portable|v?[0-9][a-z0-9.-]*))*\.zip$/i;
function validFile(a) {
  if (
    !a ||
    !count(a.size) ||
    !a.size ||
    !count(a.download_count) ||
    !win.test(a.name) ||
    /source|debug|symbols|arm64|\.sig/i.test(a.name)
  )
    return false;
  return (
    a.browser_download_url?.startsWith(releases + "/download/") &&
    decodeURIComponent(a.browser_download_url.split("/").pop()) === a.name
  );
}
export function normalize(stars, list) {
  const rows = list
    .filter((r) => !r.draft && r.published_at)
    .sort((a, b) => Date.parse(b.published_at) - Date.parse(a.published_at))
    .map((r) => {
      const file = r.assets.find((a) => a.state === "uploaded" && validFile(a));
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
              browser_download_url: file.browser_download_url,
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
        (r.file === null || validFile(r.file)),
    )
  )
    throw Error("Invalid release data");
  return data;
}
