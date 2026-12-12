# Z Browser 0.3.13 R6 — тестовая сборка

1. Закройте браузер. Сохраните профиль и папку проекта. Распакуйте патч поверх R5 в D:\Z с заменой файлов; не удаляйте .git, Cargo.lock, OAuth и профиль. Патч не перезаписывает существующий публичный ключ.
2. `BUILD.bat` → запустите именно `dist\Z Browser.exe`. На обычной странице справа от адресной строки (перед загрузками) будет постоянная кнопка PiP. При полноэкранном видео проверяйте кнопку в панели YouTube или над видео при наведении. Alt+Shift+P остаётся. Кнопка в панели браузера работает с видео в основном документе; iframe — через кнопку/горячую клавишу в самом фрейме. При полном экране панель браузера скрыта.
3. Настройки → Обновления → Проверить обновления. Если соединение не проходит, пришлите точный текст ошибки. Номер R6 не меняет версию Cargo (0.3.13), поэтому старый релиз не предлагается.
4. Один раз: `GENERATE_KEYS.bat` → парольная фраза → `BUILD.bat`. Понадобятся Python 3.11+ и OpenSSL 3 (поддерживается OpenSSL из Git for Windows). Закоммитьте только публичный ключ. Закрытый ключ остаётся у разработчика вне репозитория.
5. Перед публикацией каждого релиза подписывайте ZIP через `SIGN_RELEASE.bat` (см. UPDATER.md) и прикрепляйте SHA256SUMS.sig к черновику. Установка без ключа/подписи заблокирована. Authenticode не реализован.

## Проверки в среде разработки
- JS syntax, memory guard, theme selection, PiP mock tests, actual local Chromium DOM with Trusted Types enabled and mocked native PiP, and OpenSSL sign/verify plus tampered ZIP/signature tests.
- Rust Windows compilation, WinHTTP against real GitHub, WebView2 native PiP and signed end-to-end install must be verified on Windows before publishing. No production key generated here. GitHub API not reachable from this environment; exact cause on the user's PC unknown.
