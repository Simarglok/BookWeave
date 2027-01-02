# BookWeave

*Weave chapters into books.*

[По-русски](#bookweave-на-русском) · [Install](#install) · [Build from source](#build-from-source) · [Instructions for agents](AGENTS.md)

BookWeave is a macOS and Windows application for fiction that is published chapter by chapter. You follow a work, and BookWeave keeps one EPUB of it up to date: all chapters, a table of contents and full metadata.

> **Status: beta.** You can [download it](https://github.com/Simarglok/BookWeave/releases) for a Mac with Apple silicon and for Windows; [how to install it](#install) is below.
>
> What works: an icon in the menu bar of macOS or beside the clock on Windows, and a window with your books. Add a work from the Archive of Our Own by its link or as a downloaded file, follow it, hear of new chapters by a notification, see what is new on the site and in the book, update by a button, download the EPUB with a cover and the author's pictures, remove a work from the list. BookWeave also replaces itself with a newer version at the press of a button. How to use it, and answers to questions, are in the program itself, under "Help".
>
> What has hardly been tried: loading from the live site of the Archive of Our Own by link has worked, but so far with two works only, and not yet with one for adults. If it fails, add the work as a downloaded file. On Windows the program has passed automatic tests, but no person has used it yet.
>
> What does not work yet: Ficbook, Calibre, and following tags and series. Planned for later are a Docker image and a browser extension that hands the open page of the Archive of Our Own over to BookWeave with one press.

## How it works

1. Add a link to a work on the Archive of Our Own, or a file you have downloaded there yourself. *Planned:* works from Ficbook, and following tags and series, which helps to find new works.
2. BookWeave checks the works you follow while it is running and shows what has changed.
3. Press "Update". BookWeave loads the work again, takes over the new and changed chapters and rebuilds the book as a single EPUB.
4. Download the EPUB. *Planned:* if Calibre is connected, BookWeave adds the book or updates the file of the existing one.

When chapter 13 comes out, your library still has one book, now with chapters 1–13. A new title does not create a duplicate, because the book is tied to the work's ID on the site.

## What goes into the EPUB

- Title, authors, language and summary.
- A cover with the title and the authors, which BookWeave draws. Each work has its own colour and pattern. If the author has put a picture at the beginning of the first chapter, you can choose it as the cover instead.
- The author's pictures, at their place in the text. They come a little after the text, and BookWeave then builds the book once more. A picture that cannot be loaded leaves its description and a link.
- Fandoms, characters, relationships, tags, rating and warnings.
- Series and number, completion status, number of chapters, date of the last update.
- A link to the original and the work's ID on the site.

## Principles

- **Your computer, your files.** BookWeave runs on your own computer and is not a public service. Books and data stay on your machine. A finished EPUB does not need BookWeave to be read.
- **Pictures come from other sites.** Authors usually keep their pictures not on the Archive of Our Own but elsewhere. To put them into the book, or to offer one as the cover, BookWeave downloads them from there, each one once. These sites can be any that the author has chosen. Such a site sees the name and version of BookWeave and the address of your internet connection, as with any page you open, but BookWeave does not tell it which work you read or who you are. You can switch this off in the settings.
- **Calibre is optional.** So are AI agents: checking for updates and building books work without them.
- **Careful with the sites.** Few requests, spaced out, only for what you follow. BookWeave does not get around paywalls, captchas or access limits.
- **For personal reading.** The rights to the texts belong to their authors. Please do not republish the books you build.

## Install

*The files are on the [releases page](https://github.com/Simarglok/BookWeave/releases), in the list "Assets" under the newest version.*

BookWeave has no installer. The file for a Mac with Apple silicon (M1 or newer) is the disk image `…-macos-arm64.dmg`, the one for Windows on an Intel or AMD processor is `…-windows-x64.zip`. There is no package for Macs with an Intel processor.

The packages carry no paid signature, so the system does not know who made them and warns at the first start. Open BookWeave only if you downloaded it from the releases page. The SHA-256 of each file is there too.

**macOS**

1. Open the downloaded file. In the window that appears, drag BookWeave onto the Applications folder.
2. Close the window and eject the BookWeave disk: click ⏏ beside its name in the sidebar of the Finder. You can delete the downloaded file now.
3. Open BookWeave from the Applications folder. macOS refuses to open it; close the message without moving the application to the Trash.
4. Open Apple menu > System Settings > Privacy & Security, scroll down to Security and click Open Anyway. The button is there for about an hour after step 3. Confirm, and enter your login password if macOS asks for it. ([Apple's page](https://support.apple.com/guide/mac-help/mh40616/mac))

From then on it opens like any other application. Its icon stays in the menu bar; in the Dock you see it only while its window is open.

**Windows**

1. Right-click the ZIP file, choose Extract All and take a folder that can stay, for example one in your user folder.
2. Start `bookweave.exe` in the folder `BookWeave`.
3. If the message "Windows protected your PC" appears, choose More info, then Run anyway. ([Microsoft's page](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation))

On Windows 11 with Smart App Control turned on, BookWeave does not start: Windows blocks programs without a signature there and [has no exception for a single one](https://support.microsoft.com/en-us/windows/smart-app-control-frequently-asked-questions-285ea03d-fa88-4d56-882e-6698afdb7003). We do not advise turning that protection off for BookWeave.

The icon is beside the clock, perhaps behind the arrow for hidden icons. The window needs Microsoft's [WebView2](https://developer.microsoft.com/microsoft-edge/webview2), which Windows 11 and most computers with Windows 10 have. Without it BookWeave opens in your browser.

**Start with the computer.** Off at first. Choose "Start with the computer" in the menu of the icon; a tick shows that it is on, and the same entry turns it off. BookWeave then starts when you log in, shows only its icon and opens no window. This is for your user account alone. On a Mac it needs macOS 13 or newer, and BookWeave has to be in the Applications folder. You can also switch it off in the settings of the system: on macOS under General > Login Items, on Windows under Apps > Startup. If BookWeave says that it is switched off in the settings, it can be switched on again only there. After moving BookWeave on Windows, open it once yourself, so that Windows learns the new place.

**Notifications.** When a work you follow has new chapters, BookWeave shows a notification, even while its window is closed, and a dot on its icon. macOS asks for your permission first; BookWeave explains it when you close the window. You can turn notifications off in the settings of BookWeave.

**Update.** When a newer version is out, BookWeave shows the button "Update to …" above the list of books, and a line in the menu of its icon. Press the button: BookWeave downloads the new version, compares it with the published SHA-256, replaces itself and opens again. Nothing is downloaded before that. Works, books and settings stay, and so does "Start with the computer". To hear of new versions, BookWeave asks GitHub for the list of releases when it starts and then once a day; it sends its own name and version and nothing about you. After a beta you are offered betas and stable releases, after a stable release only stable ones.

If BookWeave cannot replace itself, for example because you may not change the folder it is in, it says so and offers the download page. Then do it yourself: quit BookWeave in the menu of its icon. On a Mac open the new file, drag BookWeave onto the Applications folder again, choose Replace and eject the disk. On Windows replace the folder `BookWeave` with the new one. Works, books and settings stay. The system may warn once more.

**Remove.** Turn off "Start with the computer" if it is on, and on Windows the notifications too. Otherwise their entries stay in the system; they do nothing, but they are still there. Quit BookWeave and delete the application or the folder. Your works and books stay in the data folder until you delete it as well:

- macOS: `~/Library/Application Support/BookWeave` (in the Finder: Go > Go to Folder)
- Windows: `%LOCALAPPDATA%\BookWeave` (paste it into the address bar of File Explorer)

Without a copy, deleting this folder deletes the saved works for good, also chapters that are no longer on the site.

## Build from source

Install Git and [Rust](https://rustup.rs/) 1.94 or newer. On macOS and Windows the program shows an icon in the menu bar or beside the clock and opens its window; closing the window leaves the program running, and the menu of the icon opens it again and quits the program. With `--no-icon`, and always on Linux, it runs in the terminal instead: it prints an address for the browser, and `Ctrl+C` stops it. A Windows terminal does not wait for `bookweave.exe` when you start it directly; `cargo run --locked -- --no-icon` waits. The page takes links to works on the Archive of Our Own and files downloaded from there, and gives the books. BookWeave asks the site for one page at a time, with pauses; when the site is busy, loading a work can take hours. You can close the window meanwhile, but the program has to keep running. Works for adults are loaded only after you have allowed it in the settings; works for registered users only come as files. Other programs can use the [API](docs/api.md). The environment variable `BOOKWEAVE_DATA` names another folder for its data.

```sh
git clone https://github.com/Simarglok/BookWeave.git
cd BookWeave
cargo test --locked
cargo run --locked
```

## Related

[BookSplice](https://github.com/Simarglok/BookSplice) joins audiobook parts into one M4B and edits and converts ebooks. Each project works on its own.

## BookWeave на русском

BookWeave – приложение для macOS и Windows, которое собирает книги, выходящие по главам. Вы подписываетесь на работу, а BookWeave поддерживает один актуальный EPUB: все главы, оглавление и метаданные.

> **Сейчас это бета-версия.** Её можно [скачать](https://github.com/Simarglok/BookWeave/releases) для Mac с процессором Apple и для Windows; [как установить](#установка) – ниже.
>
> Что работает: значок в строке меню macOS или у часов Windows и окно с вашими книгами. Можно добавить работу с Archive of Our Own по ссылке или скачанным файлом, отслеживать её, получать уведомления о новых главах, видеть, что нового на сайте и в книге, обновлять кнопкой, скачивать EPUB с обложкой и картинками автора и убирать работу из списка. Сам BookWeave тоже обновляется кнопкой, когда выходит новая версия. Инструкция и ответы на вопросы есть в самой программе: кнопка «Помощь». Если сайт занят, загрузка может длиться часами: окно можно закрыть, но программа должна работать. Работы для взрослых загружаются только после разрешения в настройках, работы для зарегистрированных пользователей добавляются только файлом.
>
> Что почти не проверено: загрузка по ссылке с настоящего сайта Archive of Our Own работает, но пока так загрузили только две работы, и ни одной для взрослых. Если загрузка не получится, добавьте работу скачанным файлом. В Windows программа прошла автоматические проверки, но никто из людей ею там ещё не пользовался.
>
> Что пока не работает: Ficbook, Calibre, подписки на теги и серии. Позже планируются образ Docker и расширение для браузера, которое одним нажатием передаёт в BookWeave открытую страницу Archive of Our Own.
>
> Программу можно и [собрать из исходного кода](#build-from-source). С параметром `--no-icon`, а на Linux всегда, она работает в терминале.

### Как это работает

1. Добавьте ссылку на работу с Archive of Our Own или файл, который вы скачали там сами. *В планах:* работы с Ficbook и подписки на теги и серии, которые помогают находить новые работы.
2. BookWeave проверяет работы, которые вы отслеживаете, пока приложение запущено, и показывает, что изменилось.
3. Нажмите «Обновить». BookWeave загрузит работу заново, возьмёт из неё новые и изменённые главы и пересоберёт книгу в один EPUB.
4. Скачайте EPUB. *В планах:* если подключён Calibre, BookWeave добавит книгу или обновит файл в существующей записи.

После выхода 13-й главы в библиотеке остаётся одна книга с главами 1–13. Смена названия не создаёт дубликат: книга связана с идентификатором работы на площадке.

### Установка

*Файлы лежат на [странице выпусков](https://github.com/Simarglok/BookWeave/releases), в списке «Assets» под самой новой версией.*

Установщика у BookWeave нет. Файл для Mac с процессором Apple (M1 и новее) – образ диска `…-macos-arm64.dmg`, для Windows на процессоре Intel или AMD – `…-windows-x64.zip`. Для Mac с процессором Intel пакета нет.

У пакетов нет платной подписи, поэтому система не знает, кто их сделал, и предупреждает при первом запуске. Открывайте BookWeave, только если скачали его со страницы выпусков. Там же указан SHA-256 каждого файла.

**macOS**

1. Откройте скачанный файл. В появившемся окне перетащите BookWeave на папку «Программы» (она может называться Applications).
2. Закройте окно и извлеките диск BookWeave: нажмите ⏏ рядом с его именем в боковом меню Finder. Скачанный файл теперь можно удалить.
3. Откройте BookWeave из папки «Программы». macOS откажется его открыть; закройте сообщение, не перемещая приложение в Корзину.
4. Откройте меню Apple > «Системные настройки» > «Конфиденциальность и безопасность», прокрутите вниз до раздела «Безопасность» и нажмите «Все равно открыть». Кнопка видна примерно час после шага 3. Подтвердите и, если macOS попросит, введите пароль для входа. ([Страница Apple](https://support.apple.com/ru-ru/guide/mac-help/mh40616/mac))

Дальше приложение открывается как любое другое. Его значок остаётся в строке меню, а в Dock BookWeave виден, только пока открыто его окно.

**Windows**

1. Нажмите на ZIP-файл правой кнопкой, выберите «Извлечь все» и укажите папку, которая останется на месте, например в папке пользователя.
2. Запустите `bookweave.exe` в папке `BookWeave`.
3. Если появится сообщение «Система Windows защитила ваш компьютер», нажмите «Подробнее», затем «Выполнить в любом случае». В вашей версии Windows слова могут немного отличаться. ([Страница Microsoft](https://learn.microsoft.com/ru-ru/windows/apps/package-and-deploy/smartscreen-reputation))

Если в Windows 11 включено интеллектуальное управление приложениями, BookWeave не запустится: Windows блокирует там программы без подписи, и [исключений для отдельных программ нет](https://support.microsoft.com/ru-ru/windows/smart-app-control-frequently-asked-questions-285ea03d-fa88-4d56-882e-6698afdb7003). Отключать эту защиту ради BookWeave мы не советуем.

Значок находится у часов, возможно, за стрелкой скрытых значков. Окну нужен компонент Microsoft [WebView2](https://developer.microsoft.com/microsoft-edge/webview2): он есть в Windows 11 и на большинстве компьютеров с Windows 10. Без него BookWeave откроется в браузере.

**Запуск вместе с компьютером.** Сначала выключен. Выберите в меню значка «Запускать вместе с компьютером»: галочка показывает, что запуск включён, тот же пункт его выключает. После этого BookWeave запускается при входе в систему, показывает только значок и не открывает окно. Настройка действует только для вашей учётной записи. На Mac нужна macOS 13 или новее, а BookWeave должен лежать в папке «Программы». Выключить запуск можно и в настройках системы: в macOS – «Основные» > «Объекты входа», в Windows – «Приложения» > «Автозагрузка». Если BookWeave сообщает, что запуск выключен в настройках системы, включить его снова можно только там. Если вы перенесли BookWeave в Windows в другую папку, один раз откройте его сами, чтобы Windows узнала новое место.

**Уведомления.** Когда у работы, которую вы отслеживаете, выходят новые главы, BookWeave показывает уведомление, даже если его окно закрыто, и точку на своём значке. На Mac для этого нужно ваше разрешение: BookWeave расскажет о нём, когда вы закроете окно. Уведомления можно выключить в настройках BookWeave.

**Обновление.** Когда выходит новая версия, над списком книг появляется кнопка «Обновить до …», а в меню значка – строка о новой версии. Нажмите кнопку: BookWeave скачает новую версию, сверит её с опубликованным SHA-256, заменит себя и откроется снова. Без нажатия ничего не скачивается. Работы, книги, настройки и запуск вместе с компьютером сохранятся. Чтобы узнать о новых версиях, BookWeave при запуске и затем раз в день запрашивает у GitHub список выпусков; он передаёт только своё название и версию и ничего о вас. После бета-версии предлагаются и бета-версии, и стабильные выпуски, после стабильной – только стабильные.

Если BookWeave не может заменить себя, например у вас нет права менять папку, где он лежит, он скажет об этом и предложит страницу загрузки. Тогда сделайте это сами: завершите BookWeave через меню значка. На Mac откройте новый файл, снова перетащите BookWeave на папку «Программы», выберите «Заменить» и извлеките диск. На Windows замените папку `BookWeave` новой. Система может предупредить ещё раз.

**Удаление.** Если включён запуск вместе с компьютером, сначала выключите его, а в Windows ещё и уведомления. Иначе записи о них останутся в системе: они ничего не делают, но лежат там. Завершите BookWeave и удалите приложение или папку. Работы и книги остаются в папке данных, пока вы не удалите и её:

- macOS: `~/Library/Application Support/BookWeave` (в Finder: «Переход» > «Переход к папке»)
- Windows: `%LOCALAPPDATA%\BookWeave` (вставьте в адресную строку Проводника)

Если копии нет, вместе с этой папкой навсегда удаляются сохранённые работы, в том числе главы, которых уже нет на сайте.

### Принципы

- **Всё остаётся у вас.** BookWeave работает на вашем компьютере, это не публичный сервис. Книги и данные хранятся у вас. Готовый EPUB читается и без BookWeave.
- **Картинки берутся с других сайтов.** У каждой книги есть обложка, которую рисует BookWeave. Если автор поместил картинку в начале первой главы, можно выбрать её. Картинки из текста встают в книгу на свои места: они приходят чуть позже текста, и тогда BookWeave собирает книгу ещё раз. Такие картинки обычно лежат не на Archive of Our Own, поэтому BookWeave один раз скачивает каждую с того сайта, который выбрал автор. Этот сайт видит название и версию BookWeave и адрес вашего подключения к интернету, как при открытии любой страницы. Какую работу вы читаете и кто вы, BookWeave ему не сообщает. Загрузку картинок можно выключить в настройках.
- **Calibre не обязателен.** ИИ-агенты тоже: проверка подписок и сборка работают без них.
- **Бережно к площадкам.** Мало запросов, с паузами, только по вашим подпискам. BookWeave не обходит платный доступ, капчи и ограничения.
- **Для личного чтения.** Права на тексты принадлежат авторам. Не публикуйте собранные книги.

## License

[MIT](LICENSE)
