const english = new Map([
  ["v0.3.14", `# Z Browser 0.3.14 Beta

An update to the minimalist browser built with Rust and WebView2 for Windows x64.

## What's new

- **Google Translate** now opens in a right sidebar with a large, high-contrast close button. Translate selected text from the context menu. The panel loads on demand and releases its WebView when closed. Only requesting a translation sends the selected text to Google.
- **Link previews** open in a floating window when you hold Alt and left-click a link. Move, resize or pin the preview, press Escape to close it or turn it into a regular tab.
- **New tabs** open to the right of the original tab. Closing the active child tab takes you back to the original tab if it is still open. Middle-clicking opens links in the background. The plus button, tab dragging and session restore work as before.
- **Telegram** now has a small channel button above the donation button in the left sidebar. You can hide it independently.
- Fixed a conflict between Alt + left-click and HTML downloads and improved middle-click handling.

Memory management, ad blocking and signed update verification are unchanged.

## Installation

For a manual install, download \`ZBrowser-0.3.14-windows-x64.zip\` from Assets, verify its checksum and extract the archive. Skip the source code archives. Requires Windows 10 or 11 x64 and WebView2 Runtime. If you have version 0.3.13, you can check for signed updates in Settings.

This is a beta release. Back up your profile. Ed25519 signatures protect updates but do not replace Windows Authenticode. Keep SmartScreen enabled.

[Support the project on CloudTips](https://pay.cloudtips.ru/p/2ae9578e)

**Developed by ztdqe.**`],
  ["v0.3.13", `# Z Browser 0.3.13 Beta

You can now update Z Browser directly from the browser.

- Z Browser checks GitHub Releases automatically, including beta releases, and shows progress as updates download in the background. Installation requires your confirmation.
- The new Updates section includes a toolbar notification, Windows system proxy support, detailed network errors and rate limiting for GitHub API requests.
- Z Browser verifies the Ed25519 signature and SHA-256 checksum before installation and backs up the previous executable. Your profile is stored separately.
- Picture-in-picture is available from a floating video button, the browser toolbar or Alt+Shift+P. The duplicate button in the YouTube player has been removed.
- Soft Light now uses neutral grays. The original light theme is available as White Prime. Window controls are centered without increasing button size.
- Cosmetic ad filtering is faster. Automatic update checks now wait 45 seconds after startup.

## Installation

To upgrade from 0.3.12, back up your profile and download \`ZBrowser-0.3.13-windows-x64.zip\` from Assets. Skip the source code archives. Verify the checksum and extract the archive. Requires Windows 10 or 11 x64 and WebView2 Runtime. Future signed updates can replace the executable directly. The full ZIP includes additional documentation and licenses.

This is a beta release. Picture-in-picture support depends on the video and WebView2. Ed25519 protects updates but does not replace Windows Authenticode. Keep SmartScreen enabled.

[Support the project on CloudTips](https://pay.cloudtips.ru/p/2ae9578e)

**Developed by ztdqe.**`],
  ["v0.3.12", `# Z Browser 0.3.12 Beta

This update to the minimalist browser built with Rust and WebView2 focuses on memory management, video and interface stability.

## What's new

- **Picture-in-picture** opens supported HTML5 videos in a floating window. Press \`Alt+Shift+P\` while the page has focus.
- **Memory management** offers three modes that lower memory targets for background web apps, put eligible tabs to sleep or optionally unload them. Active media, picture-in-picture, downloads and pinned tabs are protected. Form and call detection relies on heuristics.
- **Faster startup** restores tab order, titles, saved icons, pinned and audio states and the selected tab. Other sites load when selected.
- **Tab dragging** works again for both tabs and shortcuts.
- **File dragging** lets you drag files from File Explorer onto websites and still copy files from the download manager.
- **Video and keyboard** improvements keep full-screen video on the current monitor and restore the interface and focus after exiting or pressing Alt+Tab. Media key support depends on the site and WebView2.
- Extensions reuse the existing WebView2 profile when possible.
- CloudTips replaces DonationAlerts. GitHub Funding now provides a Sponsor button.
- Fixed local builds when changing versions and updating Cargo.lock.

## Memory usage

Typical memory usage is around **600 MB**. Actual usage varies and can be higher with demanding web apps or many tabs. No controlled benchmark has confirmed a multiple-fold advantage over other browsers.

## Installation

1. Download \`ZBrowser-0.3.12-windows-x64.zip\` from the release assets. Skip the source code archives.
2. Check the SHA-256 hash against \`SHA256SUMS.txt\` and extract the entire archive.
3. Run \`Z Browser.exe\`. You need Windows 10 or 11 x64 and an up-to-date [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/). Rust and Visual Studio are optional.

Before upgrading, close the browser and back up \`%LOCALAPPDATA%\\ZBrowser\`. Replace the program files and keep your profile.

This is a beta release. The executable is unsigned. Keep SmartScreen enabled. Picture-in-picture and extension support depend on the site and runtime. Google sign-in is experimental and may require your own OAuth configuration. Pin important tabs.

[Support the project on CloudTips](https://pay.cloudtips.ru/p/2ae9578e)

**Developed by ztdqe.**`],
]);

export function releaseBody({ tag, body }, en) {
  // Future GitHub releases can include both languages in a single description.
  const [ru, translation] = body.split(/^<!-- EN -->\s*$/m, 2);
  if (!en) return ru;
  if (translation?.trim()) return translation.trim();
  if (!/[а-яё]/i.test(ru)) return ru;
  return english.get(tag) ??
    "English release notes are not available yet. See the original notes on GitHub Releases.";
}
