# Z Browser • сайт

Целевой адрес — https://ztdqe.github.io/ZBrowser/. Исходники сайта находятся в website/, публикация описана в .github/workflows/website.yml. Сборка использует Node.js 24, Vite, JavaScript без фреймворка и CSS. Для просмотра отдельного HTML-файла достаточно открыть его в браузере. В нём зафиксирован снимок релизов на момент сборки.

## Первая публикация

1. Распакуйте ZIP. В корне должны быть website и скрытая папка .github. Не загружайте сам архив в репозиторий.
2. Откройте https://github.com/ztdqe/ZBrowser/settings/pages и в Build and deployment → Source выберите GitHub Actions. Если уже выбрано, оставьте как есть. В Settings → Actions → General должны быть разрешены GitHub Actions и официальные действия GitHub.
3. Добавьте в корень ветки main папку website и **только** файл .github/workflows/website.yml из второй папки. Существующую .github не заменяйте. Файл windows.yml, Cargo, assets и src остаются как есть.
4. На планшете можно открыть https://github.dev/ztdqe/ZBrowser в браузере, выбрать main, загрузить файлы в Explorer и зафиксировать изменения через Source Control. Если выбор каталога недоступен, создайте website и website/public через New Folder и загрузите файлы каждой папки отдельно. Скрытый .gitignore для публикации необязателен. Для workflow откройте существующую .github/workflows и загрузите website.yml. Если GitHub блокирует добавление workflow в редакторе, используйте Add file → Create new file на github.com, укажите путь .github/workflows/website.yml и вставьте текст файла без изменений.
5. Если main защищена, создайте ветку и перенесите изменения через pull request. Первый запуск произойдёт при попадании файлов в main.
6. В Actions → Z Browser website проверьте шаг deploy. В случае ожидания подтверждения откройте Review deployments. Для автоматических запусков с тегов проверьте Settings → Environments → github-pages. При ограничении веток разрешите main и теги выпусков v*. Сам workflow всегда читает сайт из main.
7. При необходимости нажмите Run workflow → main. Откройте сайт и https://ztdqe.github.io/ZBrowser/releases.json. Сверьте первую запись rows с GitHub Releases. Если Pages показывает 404, проверьте источник публикации, успешный deploy и регистр ZBrowser в URL. Встроенный Windows x64 build может отдельно стартовать на push в main по своим прежним правилам.

### Вариант через Git

Из корня локальной копии репозитория после копирования файлов выполните

```sh
git add website .github/workflows/website.yml
git diff --cached --stat
git commit -m "Add the Z Browser website and Pages workflow"
git push origin main
```

## Локальная проверка

```sh
cd website
npm ci
npm test
npm run refresh
npm run dev
```

Откройте http://localhost:5173/ZBrowser/. Для проверки итоговой сборки выполните npm run build и npm run preview. Адрес по умолчанию — http://localhost:4173/ZBrowser/. В Pages передаётся только dist. Вручную коммитить dist и node_modules не нужно.

## Как обновляются данные

- События release, включая published и edited, запускают сборку. Также предусмотрены ручной запуск, изменения сайта в main и расписание каждые шесть часов по UTC. Если другой workflow публикует релиз с GITHUB_TOKEN и GitHub не создаёт вторичный запуск, обновление подхватит расписание. GitHub может приостановить расписание после длительного отсутствия активности публичного репозитория. Оно включается снова в Actions.
- refresh.js получает звёзды и все страницы Releases. Токен GitHub выдаётся автоматически только шагу refresh. В браузере читается один статический releases.json. Персональный токен создавать не нужно.
- Версии сортируются по published_at, статус берётся из prerelease. Учитываются скачивания только ZIP Windows x64 конкретного релиза. Поддерживается используемая проектом схема ZBrowser-<версия>-windows-x64.zip. Без подходящего ZIP кнопка ведёт на Releases. Перед изменением схемы имён проверьте data.js и tests.js.
- В архиве сохранён исходный снимок реальных данных. Перед сборкой загружается предыдущий опубликованный JSON. При сбое API выбирается более свежая валидная копия из двух. Если обе недоступны, остаётся ссылка на Releases. При сбое самой сборки новый деплой не происходит.
- Полный текст релиза доступен по кнопке «Все обновления». Краткий список строится из первых предложений пяти пунктов. Markdown обрабатывают markdown-it и DOMPurify. Сырой HTML отключён. Внешние картинки из описаний не загружаются.
- Тексты FAQ основаны на README.md, PRIVACY.md, LICENSE-NOTICE.md, assets/shell.html и src/browser.rs из main (fd75a2a). Название OPEN SOURCE оставлено по макету. Публичный доступ к коду сам по себе не предоставляет открытой лицензии. Условия использования определяет автор.
- public/logo.png скопирован без изменений. public/browser.webp получен из настоящей оболочки assets/shell.html при ширине 890 и высоте 560, с масштабом 2. Для ярлыков использованы монохромные значки Simple Icons. Фон — wave.svg, металлическая пластина и отражения сделаны в CSS. preview.jpg служит для Open Graph. Снимки интерфейса и статические тексты не меняются при публикации релизов.
- Язык интерфейса записывается в localStorage. Сайт не включает аналитику. Шрифт Inter и все визуальные ресурсы отдаются локально. Лицензии сторонних компонентов находятся в public/third-party.txt.

Чтобы собрать отдельный HTML для локального просмотра, запустите `npm run standalone` после `npm ci`. Результат появится в offline/ZBrowser-Preview.html. На Pages этот файл не отправляется.
