import "@fontsource-variable/inter";
import "./style.css";
import "./winter.js";
import {
  createElement,
  Zap,
  Shield,
  PictureInPicture2,
  RefreshCw,
  SlidersHorizontal,
  PanelsTopLeft,
  Puzzle,
  Languages,
  ChevronDown,
  Download,
  ArrowUpRight,
  Heart,
  Menu,
  Star,
  ArrowRight,
} from "lucide";
import { siGithub, siTelegram } from "simple-icons";
import { releaseBody } from "./release-notes.js";
import { features, faq } from "./content.js";
import { check, repo, releases } from "./data.js";
const $ = (s) => document.querySelector(s),
  all = (s) => [...document.querySelectorAll(s)];
const icons = {
  Zap,
  Shield,
  PictureInPicture2,
  RefreshCw,
  SlidersHorizontal,
  PanelsTopLeft,
  Puzzle,
  Languages,
  ChevronDown,
  Download,
  ArrowUpRight,
  Heart,
  Menu,
  Star,
  ArrowRight,
};
const icon = (k) =>
  k === "github" || k === "telegram"
    ? '<svg aria-hidden="true" viewBox="0 0 24 24" fill="currentColor"><path d="' +
      (k === "github" ? siGithub : siTelegram).path +
      '"/></svg>'
    : createElement(icons[k], { "stroke-width": 1.7, "aria-hidden": "true" })
        .outerHTML;
all("[data-i]").forEach((i) => (i.outerHTML = icon(i.dataset.i)));
all("[data-en]").forEach((n) => (n.dataset.ru = n.textContent));
let en = false,
  data,
  notes,
  active;
try {
  en = localStorage.getItem("language") === "en";
} catch {}
const t = (ru, eng) => (en ? eng : ru);
const escape = (s) => {
  const el = document.createElement("span");
  el.textContent = s;
  return el.innerHTML;
};
const accordion = (label, content, open = false) =>
  `<article class="card accordion"><button aria-expanded="${open}">${label}${icon("ChevronDown")}</button><div class="fold" ${open ? "" : "inert"}><div><div class="answer">${content}</div></div></div></article>`;
document.addEventListener("click", (e) => {
  const button = e.target.closest(".accordion button");
  if (button) {
    let open = button.getAttribute("aria-expanded") !== "true";
    button.setAttribute("aria-expanded", open);
    button.nextElementSibling.inert = !open;
  }
  if (!e.target.closest("header")) menu(false);
});
function menu(v) {
  $("#burger").setAttribute("aria-expanded", v);
  $("#nav").classList.toggle("open", v);
}
$("#burger").onclick = () => menu(!$("#nav").classList.contains("open"));
$("header").onclick = (e) => {
  if (e.target.closest("a")) menu(false);
};
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape" && $("#nav").classList.contains("open")) {
    menu(false);
    $("#burger").focus();
  }
});
const nav = all("nav a");
function track(force = false) {
  const current =
    [...nav]
      .sort((a, b) => $(b.hash).offsetTop - $(a.hash).offsetTop)
      .find((a) => $(a.hash).getBoundingClientRect().top <= 145) || nav[0];
  if (!force && active === current) return;
  active = current;
  nav.forEach((n) => n.removeAttribute("aria-current"));
  current.setAttribute("aria-current", "location");
  $("#pill").style.cssText =
    "width:" +
    current.offsetWidth +
    "px;transform:translateX(" +
    current.offsetLeft +
    "px)";
}
addEventListener("scroll", () => track(), { passive: true });
addEventListener("resize", () => track(true));
document.fonts.ready.then(() => track(true));
function localize() {
  document.documentElement.lang = t("ru", "en");
  const capture = $(".seyl-capture");
  if (capture) capture.alt = t("Стартовая страница Seyl в Windows", capture.dataset.altEn);
  document.title = t(
    "Seyl — минималистичный браузер для Windows",
    "Seyl — Minimalist browser for Windows",
  );
  all("[data-en]").forEach(
    (el) => (el.textContent = en ? el.dataset.en : el.dataset.ru),
  );
  $("#lang").firstChild.nodeValue = t("RU ", "EN ");
  $("#lang").ariaLabel = t("Switch to English", "Переключить на русский");
  $("#burger").ariaLabel = t("Меню", "Menu");
  $(".down").ariaLabel = nav[1].textContent;
  $("#grid").innerHTML = features
    .map(
      ([i, a, b, c, d], j) =>
        `<article class="card feature reveal" style="--delay:${(j % 4) * 55}ms">${icon(i)}<h3>${t(a, c)}</h3><p>${t(b, d)}</p></article>`,
    )
    .join("");
  const opened = all("#questions button").map((b) => b.ariaExpanded === "true");
  const links = {
    3: [
      "https://developer.microsoft.com/microsoft-edge/webview2/",
      "Microsoft WebView2",
    ],
    10: [repo + "/blob/main/PRIVACY.md", t("Подробнее", "Learn more")],
    13: [$("a.tg").href, t("Открыть Telegram", "Open Telegram")],
  };
  $("#questions").innerHTML = faq
    .map(([a, b, c, d], i) =>
      accordion(
        t(a, c),
        t(b, d) +
          (links[i]
            ? ' <a href="' + links[i][0] + '">' + links[i][1] + " ↗</a>"
            : ""),
        opened[i] ?? i === 0,
      ),
    )
    .join("");
  render();
  track(true);
  observe();
}
$("#lang").onclick = () => {
  en = !en;
  try {
    localStorage.setItem("language", t("ru", "en"));
  } catch {}
  localize();
  if (!reduced.matches)
    $("main").animate([{ opacity: 0.55 }, { opacity: 1 }], { duration: 280 });
};
const format = (n) => n.toLocaleString(t("ru-RU", "en-US"));
function title(r) {
  return (
    escape(r.tag) +
    ' <span class="status">' +
    (r.beta ? "Beta" : t("Стабильная", "Stable")) +
    "</span> <time>" +
    new Date(r.date).toLocaleDateString(t("ru-RU", "en-US"), {
      day: "numeric",
      month: "long",
      year: "numeric",
    }) +
    "</time>"
  );
}
function render() {
  const first = data?.rows[0],
    file = first?.file;
  $("#download").href = file?.browser_download_url || releases;
  $("#cta").textContent = file
    ? t("Скачать для Windows", "Download for Windows")
    : "GitHub Releases";
  $("#meta").textContent =
    data === undefined
      ? t("Загрузка…", "Loading…")
      : first
        ? [
            first.tag,
            first.beta ? "Beta" : t("Стабильная", "Stable"),
            file && format(+(file.size / 1048576).toFixed(2)) + t(" МБ", " MB"),
          ]
            .filter(Boolean)
            .join("   ·   ")
        : t(
            "Смотрите доступные версии на GitHub",
            "See available versions on GitHub",
          );
  $("#stars").innerHTML = data
    ? icon("Star") +
      " " +
      format(data.stars) +
      " " +
      t("на GitHub", "on GitHub")
    : "";
  $("#historyLink").href = first ? "#history" : releases;
  if (!first) {
    $("#latest").innerHTML =
      data === undefined
        ? $("#meta").textContent
        : '<a class="btn" href="' +
          releases +
          '">' +
          t("Открыть GitHub Releases", "Open GitHub Releases") +
          " ↗</a>";
    return;
  }
  const renderNotes = (r) => notes(releaseBody(r, en));
  const html = renderNotes(first);
  const tmp = document.createElement("div");
  tmp.innerHTML = html;
  const points = [...tmp.querySelectorAll("li")]
    .slice(0, 5)
    .map((li) => {
      const text = li.textContent.trim().split(/(?<=[.!?])\s+/)[0];
      return (
        "<li>" +
        escape(
          text.length > 145
            ? text.slice(0, 142).replace(/\s+\S*$/, "") + "…"
            : text,
        ) +
        "</li>"
      );
    })
    .join("");
  $("#latest").innerHTML =
    `<div class="byline">${title(first)}</div><div class="card update"><div>${points ? "<ul>" + points + "</ul>" : escape(tmp.textContent.slice(0, 300))}</div><aside>${file ? "<span>" + icon("Download") + " " + t("Скачиваний", "Downloads") + " · " + format(file.download_count) + "</span>" : ""}<button class="btn" id="more" aria-controls="history" aria-expanded="${!$("#history").hidden}">${t("Все обновления", "All updates")}${icon("ArrowRight")}</button></aside></div>`;
  const open = all("#versions button").map((b) => b.ariaExpanded === "true");
  $("#versions").innerHTML = data.rows
    .map((r, i) =>
      accordion(
        "<span>" + title(r) + "</span>",
        '<div class="markdown">' +
          renderNotes(r) +
          '</div><a href="' +
          releases +
          "/tag/" +
          encodeURIComponent(r.tag) +
          '">GitHub Releases ↗</a>',
        open[i] ?? i === 0,
      ),
    )
    .join("");
  $("#more").onclick = () => {
    if ($("#history").hidden) {
      showHistory();
      $("#history").scrollIntoView();
      $("#versions button").focus({ preventScroll: true });
    } else {
      $("#history").hidden = true;
      $("#more").ariaExpanded = "false";
      if (location.hash === "#history")
        history.replaceState(null, "", "#updates");
    }
  };
  $("#historyLink").onclick = showHistory;
  if (location.hash === "#history") {
    showHistory();
    $("#history").scrollIntoView();
  }
}
function showHistory() {
  $("#history").hidden = false;
  $("#more").ariaExpanded = "true";
}
const reduced = matchMedia("(prefers-reduced-motion: reduce)");
const observer = new IntersectionObserver(
  (entries) =>
    entries.forEach((e) => {
      if (e.isIntersecting) {
        e.target.classList.add("visible");
        observer.unobserve(e.target);
      }
    }),
  { rootMargin: "60px" },
);
function observe() {
  all(".reveal:not(.visible)").forEach((el) => observer.observe(el));
}
const hero = $("#home");
// Use the original hero surface, not the transformed screenshot's bounds.
const tilt = $("#tilt");
const tiltAllowed = matchMedia("(hover: hover) and (pointer: fine) and (min-width: 1000px)");
let aimX = 0, aimY = 0, angleX = 0, angleY = 0, tiltFrame = 0;
function clearTilt() {
  cancelAnimationFrame(tiltFrame);
  tiltFrame = 0;
  aimX = aimY = angleX = angleY = 0;
  tilt.style.removeProperty("transform");
  tilt.classList.remove("is-tilting");
}
function drawTilt() {
  tiltFrame = 0;
  if (!tiltAllowed.matches || reduced.matches || document.hidden) return clearTilt();
  angleX += (aimX - angleX) * 0.13;
  angleY += (aimY - angleY) * 0.13;
  const settling = Math.abs(aimX - angleX) + Math.abs(aimY - angleY) > 0.015;
  if (!settling && aimX === 0 && aimY === 0) return clearTilt();
  tilt.style.transform = "rotateY(" + angleY.toFixed(3) + "deg) rotateX(" + angleX.toFixed(3) + "deg)";
  if (settling) tiltFrame = requestAnimationFrame(drawTilt);
}
function requestTilt() {
  if (!tiltFrame) {
    tilt.classList.add("is-tilting");
    tiltFrame = requestAnimationFrame(drawTilt);
  }
}
function returnTilt() {
  aimX = aimY = 0;
  if (tiltFrame || angleX || angleY) requestTilt();
}
hero.addEventListener("pointermove", e => {
  if (!tiltAllowed.matches || reduced.matches || e.pointerType !== "mouse") return;
  const box = hero.getBoundingClientRect();
  const normalized = (offset, size) => Math.max(-0.5, Math.min(0.5, offset / size - 0.5));
  aimY = normalized(e.clientX - box.left, box.width) * 5;
  aimX = -normalized(e.clientY - box.top, box.height) * 5;
  requestTilt();
}, { passive: true });
hero.addEventListener("pointerleave", returnTilt);
hero.addEventListener("pointercancel", returnTilt);
window.addEventListener("blur", returnTilt);
document.addEventListener("visibilitychange", () => { if (document.hidden) clearTilt(); });
tiltAllowed.addEventListener("change", clearTilt);
reduced.addEventListener("change", clearTilt);
localize();
new IntersectionObserver((entries) =>
  entries.forEach((e) =>
    e.target.classList.toggle("paused", !e.isIntersecting),
  ),
).observe(hero);
Promise.all([
  fetch(import.meta.env.BASE_URL + "releases.json", { cache: "no-cache" })
    .then((r) => r.json())
    .then(check),
  import("./notes.js"),
])
  .then(([json, md]) => {
    data = json;
    notes = md.default;
  })
  .catch(() => {
    data = null;
  })
  .finally(() => {
    render();
    track(true);
  });
