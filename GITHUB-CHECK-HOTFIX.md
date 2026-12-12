# Z Browser 0.3.13 — GitHub check guard

Apply over Release Prep. Only src/browser.rs and src/update_http.rs are replaced. Existing public/private signing keys are untouched.

- One release-list request per minute per running process.
- HTTP 403/429 exposes rate-limit remaining and numeric Retry-After; a minimum five-minute pause and a longer reset/retry deadline are applied to API checks.
- Does not change proxy, TLS verification, signature verification, version or release URLs.
- Runtime verification on Windows is still required; no Rust compiler is available in this environment.
