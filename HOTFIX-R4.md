# Z Browser 0.3.13 R4 — PiP fullscreen

Based on R3. In R3 the hover overlay and scan explicitly rejected document.fullscreenElement. R4 removes that condition and places the overlay in the fullscreen player container (or in the document-level top layer for a direct fullscreen video). Mousemove is also handled alongside pointermove, sharing the existing throttle. Native site/runtime PiP restrictions still apply. The actual OS floating window and fullscreen rendering on Windows need testing.

Close the browser, extract the patch over D:\Z, run BUILD.bat, then start dist\Z Browser.exe. Check ordinary and fullscreen YouTube: move the mouse over the video, look for the button at the upper right, click it. Also check Alt+Shift+P, return from fullscreen and embedded videos. No change to theme, updater, Cargo version or profile.

Node tests for normal and fullscreen hover and clicks, memory guard and source/JS checks pass. Chromium integration test could not run because navigation to localhost was blocked by administrator policy. No Windows build was performed here. Do not publish until tested on Windows.
