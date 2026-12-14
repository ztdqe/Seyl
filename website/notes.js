import MarkdownIt from "markdown-it";
import DOMPurify from "dompurify";
const md = new MarkdownIt({ html: false, linkify: true, breaks: true });
export default (body) => {
  const fragment = DOMPurify.sanitize(md.render(body), {
    RETURN_DOM_FRAGMENT: true,
    ALLOWED_TAGS: [
      "h1",
      "h2",
      "h3",
      "h4",
      "h5",
      "h6",
      "p",
      "em",
      "strong",
      "s",
      "code",
      "pre",
      "blockquote",
      "ul",
      "ol",
      "li",
      "a",
      "hr",
      "br",
      "table",
      "thead",
      "tbody",
      "th",
      "tr",
      "td",
    ],
    ALLOWED_ATTR: ["href", "title"],
  });
  for (const a of fragment.querySelectorAll("a")) {
    const href = a.getAttribute("href") || "";
    if (/^https?:\/\//i.test(href)) a.rel = "noopener noreferrer";
    else if (/^[\w.\/-]+\.md(#.*)?$/.test(href))
      a.href = new URL(
        href,
        "https://github.com/ztdqe/ZBrowser/blob/main/",
      ).href;
    else a.replaceWith(a.textContent);
  }
  const box = document.createElement("div");
  box.append(fragment);
  return box.innerHTML;
};
