# BookWeave

*Weave chapters into books.*

[По-русски](#bookweave-на-русском) · [Build from source](#build-from-source) · [Instructions for agents](AGENTS.md)

BookWeave is a macOS and Windows application for fiction that is published chapter by chapter. You follow a work, and BookWeave keeps one EPUB of it up to date: all chapters, a table of contents, a cover and full metadata.

> **Status: early development.** There is no released version yet. This page describes the plan for the first one. What works so far, built from source: an icon in the menu bar of macOS or beside the clock on Windows, and a web interface in your own browser, served by the program on your computer. Add a work from the Archive of Our Own by its link or as a downloaded file, follow it, see what is new on the site and in the book, update by a button, download the EPUB. Ficbook, Calibre, and following tags and series do not work yet. A Docker image is planned for later. Also planned for later is a browser extension that hands the open page of the Archive of Our Own over to BookWeave with one press.

## How it will work

1. Add a link to a work on the Archive of Our Own or Ficbook. Following tags and series helps to find new works. For the Archive of Our Own you can also hand over a file you have downloaded yourself.
2. BookWeave checks what you follow while the application is running and shows what has changed.
3. Choose an update. BookWeave downloads the new and changed chapters and rebuilds the whole work as a single EPUB.
4. Download the EPUB. If Calibre is connected, BookWeave adds the book or updates the file of the existing one.

When chapter 13 comes out, your library still has one book, now with chapters 1–13. A new title does not create a duplicate, because the book is tied to the work's ID on the site.

## What goes into the EPUB

- Title, authors, translator, language, summary, and the cover when there is one.
- Fandoms, characters, relationships, tags, rating and warnings.
- Series and number, completion status, number of chapters, date of the last update.
- A link to the original and the work's ID on the site.

## Principles

- **Your computer, your files.** BookWeave runs on your own computer and is not a public service. Books and data stay on your machine. A finished EPUB does not need BookWeave to be read.
- **Calibre is optional.** So are AI agents: checking for updates and building books work without them.
- **Careful with the sites.** Few requests, spaced out, only for what you follow. BookWeave does not get around paywalls, captchas or access limits.
- **For personal reading.** The rights to the texts belong to their authors. Please do not republish the books you build.

## Build from source

Install Git and [Rust](https://rustup.rs/) 1.94 or newer. On macOS and Windows the program shows an icon in the menu bar or beside the clock and opens its page in your browser; the menu of the icon opens the page again and quits the program. With `--no-icon`, and always on Linux, it runs in the terminal instead: it prints an address for the browser, and `Ctrl+C` stops it. A Windows terminal does not wait for `bookweave.exe` when you start it directly; `cargo run --locked -- --no-icon` waits. The page takes links to works on the Archive of Our Own and files downloaded from there, and gives the books. BookWeave asks the site for one page at a time, with pauses; when the site is busy, loading a work can take hours. You can close the page meanwhile, but the program has to keep running. Works for adults are loaded only after you have allowed it in the settings; works for registered users only come as files. Other programs can use the [API](docs/api.md). The environment variable `BOOKWEAVE_DATA` names another folder for its data.

```sh
git clone https://github.com/Simarglok/BookWeave.git
cd BookWeave
cargo test --locked
cargo run --locked
```

## Related

[BookSplice](https://github.com/Simarglok/BookSplice) joins audiobook parts into one M4B and edits and converts ebooks. Each project works on its own.

## BookWeave на русском

BookWeave – приложение для macOS и Windows, которое собирает книги, выходящие по главам. Вы подписываетесь на работу, а BookWeave поддерживает один актуальный EPUB: все главы, оглавление, обложка и метаданные.

> **Проект в начале разработки.** Выпущенной версии пока нет, ниже описан план первой. Пока работает сборка из исходного кода: значок в строке меню macOS или у часов Windows и страница в вашем браузере, которую программа предоставляет на вашем компьютере. С параметром `--no-icon`, а на Linux всегда, программа работает в терминале. Уже можно добавить работу с Archive of Our Own по ссылке или скачанным файлом, отслеживать её, видеть, что нового на сайте и в книге, обновлять кнопкой и скачивать EPUB. Если сайт занят, загрузка может длиться часами: страницу можно закрыть, но программа должна работать. Работы для взрослых загружаются только после разрешения в настройках, работы для зарегистрированных пользователей добавляются только файлом. Ficbook, Calibre и подписки на теги и серии пока не работают. Образ Docker планируется позже. Также позже планируется расширение для браузера, которое одним нажатием передаёт в BookWeave открытую страницу Archive of Our Own.

### Как это будет работать

1. Добавьте ссылку на работу с Archive of Our Own или Ficbook. Подписки на теги и серии помогают находить новые работы. Для Archive of Our Own можно также передать файл, который вы скачали сами.
2. BookWeave проверяет подписки, пока приложение запущено, и показывает, что изменилось.
3. Выберите обновление. BookWeave загрузит новые и изменённые главы и пересоберёт всю работу в один EPUB.
4. Скачайте EPUB. Если подключён Calibre, BookWeave добавит книгу или обновит файл в существующей записи.

После выхода 13-й главы в библиотеке остаётся одна книга с главами 1–13. Смена названия не создаёт дубликат: книга связана с идентификатором работы на площадке.

### Принципы

- **Всё остаётся у вас.** BookWeave работает на вашем компьютере, это не публичный сервис. Книги и данные хранятся у вас. Готовый EPUB читается и без BookWeave.
- **Calibre не обязателен.** ИИ-агенты тоже: проверка подписок и сборка работают без них.
- **Бережно к площадкам.** Мало запросов, с паузами, только по вашим подпискам. BookWeave не обходит платный доступ, капчи и ограничения.
- **Для личного чтения.** Права на тексты принадлежат авторам. Не публикуйте собранные книги.

## License

[MIT](LICENSE)
