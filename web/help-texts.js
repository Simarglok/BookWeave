// The help: a short manual, then questions. `t` is the language's part of
// texts.js, so the buttons are named here as they are on the screen. The names
// in the menu of the icon are compared with the program by a test in src/tray/.
//
// A text is a paragraph. Besides: `steps` in order, a `list`, a `place` to copy,
// a `link` (to another site, or with "#" to a part of the help), and `more`, a
// part that opens.

const RELEASES = "https://github.com/Simarglok/BookWeave/releases";
// What these pages say was compared with the texts here on 1 January 2027.
const APPLE = (lang) => `https://support.apple.com/${lang}/118661`;
const GOOGLE = (lang) => `https://support.google.com/googleplay/answer/11012086?hl=${lang}&co=GENIE.Platform%3DDesktop`;
const KINDLE = "https://www.amazon.com/sendtokindle";
const KOBO = "https://help.kobo.com/hc/en-us/articles/360024775093";
const THORIUM = "https://thorium.edrlab.org/";
const WEBVIEW2 = "https://developer.microsoft.com/microsoft-edge/webview2";
const MAC_FOLDER = "~/Library/Application Support/BookWeave";
const WINDOWS_FOLDER = "%LOCALAPPDATA%\\BookWeave";

const ru = (t) => ({
  title: "Помощь",
  back: "К моим книгам",
  showAll: "Открыть все ответы",
  hideAll: "Закрыть все ответы",
  newTab: "откроется в браузере",
  manual: {
    id: "help-manual",
    title: "Как пользоваться",
    about: "BookWeave собирает работу с сайта Archive of Our Own (AO3) в одну книгу и пополняет её, когда выходят новые главы.",
    parts: [
      {
        id: "help-link",
        title: "Добавьте работу по ссылке",
        body: [
          {
            steps: [
              "Откройте работу на AO3 и скопируйте её адрес из адресной строки браузера.",
              `Вставьте адрес в поле «${t.link}» и нажмите «${t.addLink}».`,
              "Подождите. Работа сразу появится в списке, а её название – когда ответит AO3.",
            ],
          },
          "Иногда загрузка занимает несколько минут, иногда несколько часов. Ждать у экрана не нужно, но BookWeave должен оставаться запущенным, а компьютер – включённым.",
          "За новыми главами такой работы BookWeave потом следит сам.",
        ],
      },
      {
        id: "help-file",
        title: "Или добавьте скачанный файл",
        body: [
          "Это быстрее: ждать ответа AO3 не придётся.",
          {
            steps: [
              "Откройте работу на AO3.",
              "Нажмите «Download» над текстом и выберите «HTML» – так называется один из видов файла. Другие виды BookWeave не читает.",
              `Нажмите «${t.addFile}» и выберите скачанный файл. Можно и просто перетащить его в BookWeave.`,
            ],
          },
          `За такой работой BookWeave сам не следит. Чтобы узнавать о новых главах, нажмите рядом с ней «${t.follow}».`,
        ],
      },
      {
        id: "help-update",
        title: "Следите за новыми главами",
        body: [
          `Пока BookWeave запущен, он примерно раз в день проверяет работы, которые отслеживает, а законченные – раз в месяц. Если на AO3 вышли новые главы, рядом с работой появится, например, «${t.onSite.new(2)}».`,
          {
            steps: [
              `Нажмите «${t.update}». BookWeave загрузит работу и соберёт книгу заново, со всеми главами.`,
              `Если прежнюю книгу вы уже скачивали, вместо этой надписи появится «${t.added(2)}». Нажмите на неё, чтобы увидеть, какие именно.`,
              "Скачайте книгу ещё раз. Файл, который вы скачали раньше, сам не меняется.",
            ],
          },
          `Не хотите ждать проверки – нажмите «${t.check}». Если работа добавлена файлом, её можно обновить и без загрузки с сайта: скачайте с AO3 новый файл и добавьте его. Вторая книга не появится, обновится прежняя.`,
          "Когда проверка находит новые главы, BookWeave присылает уведомление, даже если его окно закрыто. Нажмите на уведомление, и откроется список с этой работой.",
          { link: ["Об уведомлениях", "#help-notify"] },
        ],
      },
      {
        id: "help-read",
        title: "Скачайте книгу и откройте её",
        body: [
          `Нажмите «${t.download}». Книга сохранится в папку «Загрузки». Файл называется по работе и автору. Рядом с кнопкой появится галочка и надпись «${t.file.there}». Чтобы увидеть файл, нажмите «${t.showFile}».`,
          "Дальше всё зависит от того, где вы читаете:",
          {
            more: "На компьютере",
            body: [
              "На Mac дважды нажмите на файл: он откроется в приложении «Книги».",
              "В Windows нужна программа для чтения. Подойдёт, например, бесплатная Thorium Reader.",
              { link: ["Сайт Thorium Reader", THORIUM] },
            ],
          },
          {
            more: "На iPhone и iPad",
            body: [
              "Если у вас Mac, откройте книгу на нём в приложении «Книги». Она появится и на iPhone или iPad, если на обоих устройствах один Аккаунт Apple и для «Книг» включён iCloud.",
              "С компьютера с Windows:",
              {
                steps: [
                  "Откройте в браузере icloud.com/iclouddrive и войдите в свой Аккаунт Apple.",
                  "Перетащите файл книги в окно.",
                  "На iPhone или iPad откройте приложение «Файлы», найдите книгу в iCloud Drive и нажмите на неё. Она откроется в «Книгах».",
                ],
              },
              { link: ["Apple: как включить iCloud для «Книг»", APPLE("ru-ru")] },
            ],
          },
          {
            more: "На телефоне или планшете с Android",
            body: [
              "Один из способов – приложение Google Play Книги. Для него нужен аккаунт Google.",
              {
                steps: [
                  "На компьютере откройте play.google.com/books и войдите в аккаунт Google.",
                  "В своей библиотеке нажмите «Загрузить файлы» и выберите файл книги.",
                  "На телефоне откройте Play Книги с тем же аккаунтом. Книга будет в библиотеке, среди загруженных.",
                ],
              },
              { link: ["Google: как загрузить свои книги", GOOGLE("ru")] },
            ],
          },
          {
            more: "На Kindle",
            body: [
              {
                steps: [
                  "На компьютере откройте страницу Send to Kindle и войдите в аккаунт Amazon – тот же, что на Kindle.",
                  "Добавьте файл книги и отправьте его. Файл может быть размером до 200 МБ.",
                  "Книга придёт на Kindle, когда он подключится к интернету.",
                ],
              },
              { link: ["Send to Kindle", KINDLE] },
            ],
          },
          {
            more: "На Kobo или PocketBook",
            body: [
              {
                steps: [
                  "Соедините читалку с компьютером кабелем.",
                  "На экране читалки подтвердите подключение к компьютеру: на Kobo это «Connect», на PocketBook – «PC-Link».",
                  "На компьютере читалка появится как ещё один диск. Скопируйте на него файл книги.",
                  "Безопасно извлеките диск и отсоедините кабель.",
                ],
              },
              { link: ["Kobo: как добавить свои книги (на английском)", KOBO] },
            ],
          },
        ],
      },
      {
        id: "help-close",
        title: "Закройте BookWeave и откройте снова",
        body: [
          "Окно BookWeave можно закрыть в любой момент: сама программа продолжит работать. Её значок – раскрытая книга – находится на Mac вверху экрана, в строке меню, а в Windows внизу, у часов.",
          {
            list: [
              "Чтобы вернуться к книгам, нажмите на значок и выберите «Открыть BookWeave». Можно и просто открыть BookWeave ещё раз, как любое приложение.",
              "Чтобы остановить программу, выберите там же «Завершить». Книги и настройки сохранятся, а прерванная загрузка продолжится после следующего запуска.",
              "Чтобы запустить её снова, откройте BookWeave как любое другое приложение.",
              "Чтобы она запускалась сама, когда вы включаете компьютер и входите в систему, выберите «Запускать вместе с компьютером». На Mac для этого нужна macOS 13 или новее, а BookWeave должен лежать в папке «Программы».",
            ],
          },
        ],
      },
    ],
  },
  questions: {
    id: "help-questions",
    title: "Вопросы и ответы",
    parts: [
      {
        id: "help-epub",
        title: "Что такое EPUB и чем его открыть?",
        body: [
          "EPUB – это электронная книга в одном файле. Текст в ней подстраивается под размер экрана, а шрифт можно увеличить. Её можно читать на телефоне, планшете, компьютере и читалке – отдельном устройстве для чтения книг. Интернет для этого не нужен.",
          "На iPhone, iPad и Mac такие файлы открывает приложение «Книги». Для других устройств тоже есть способы.",
          { link: ["Как открыть книгу на вашем устройстве", "#help-read"] },
        ],
      },
      {
        id: "help-slow",
        title: "Почему загрузка идёт так долго? Можно ли закрыть окно?",
        body: [
          "Окно закрыть можно. Программа должна оставаться запущенной, а компьютер не должен спать: во сне ничего не загружается.",
          "AO3 часто перегружен и тогда отказывает программам. BookWeave ждёт и пробует снова сам: сначала через 15 минут, потом всё реже. Когда будет следующая попытка, написано над списком книг. Чтобы не мешать сайту, BookWeave открывает по одной его странице, с паузой около минуты, и не больше ста за сутки. Если AO3 отказывает больше недели, BookWeave прекратит попытки и напишет об этом.",
          "Если книга нужна сейчас, добавьте её скачанным файлом.",
        ],
      },
      {
        id: "help-private",
        title: "Видят ли мои книги другие?",
        body: [
          "Сама программа и все ваши книги находятся на этом компьютере, а не в интернете. Открыть BookWeave с другого компьютера или с телефона нельзя.",
          "Ваши книги может увидеть тот, кто пользуется этим компьютером под вашей учётной записью или управляет им как администратор. В интернете BookWeave обращается к AO3: проверяет и загружает работы, которые вы добавили. И ещё к GitHub, где он опубликован: при запуске и раз в день узнаёт, не вышла ли новая версия, а скачивает её, только когда вы нажмёте кнопку. О вас и ваших книгах он GitHub ничего не сообщает. Если в работе есть картинки, BookWeave скачивает их с тех сайтов, где они лежат: подробнее в ответе «Почему в книге нет картинок или вместо них ссылки?».",
        ],
      },
      {
        id: "help-icon",
        title: "Где значок BookWeave? Я его не вижу",
        body: [
          "Чтобы вернуться к книгам, значок не нужен: откройте BookWeave ещё раз, как любое приложение. Второй программы не появится, откроется та, что уже работает.",
          {
            list: [
              "На Mac значок вверху экрана, справа. В Dock BookWeave виден, только пока открыто его окно. Если значков много, он может не поместиться: закройте другие программы, у которых там есть значки. В новых версиях macOS проверьте ещё «Системные настройки» > «Строка меню»: в части «Разрешить в строке меню» BookWeave должен быть включён.",
              "В Windows значок справа внизу, у часов. Возможно, он спрятан: нажмите там на стрелку. Из открывшегося окошка его можно перетащить к часам, и он останется на виду.",
            ],
          },
        ],
      },
      {
        id: "help-no-answer",
        title: "Написано «BookWeave не отвечает» или «Нет доступа». Что делать?",
        body: [
          "Закройте BookWeave и откройте его ещё раз: как любое приложение или через его значок. С книгами ничего не случилось.",
          "Если не помогло, выберите в меню значка «Завершить» и запустите BookWeave снова.",
          "Если BookWeave открыт у вас в браузере, закройте эту вкладку. Закладка на неё не поможет: после каждого запуска адрес другой.",
        ],
      },
      {
        id: "help-browser",
        title: "Почему BookWeave открылся в браузере, а не в своём окне?",
        body: [
          "Значит, показать своё окно на этом компьютере не получилось. Причина была в сообщении, которое появилось при открытии. В браузере BookWeave умеет то же самое, а книги по-прежнему хранятся только у вас. Скачанная книга попадёт туда же, куда и другие файлы из браузера.",
          "В Windows окну нужен компонент Microsoft WebView2. Обычно он уже есть. Если его нет, установите его со страницы Microsoft, затем завершите BookWeave через меню значка и запустите снова. На Mac для окна нужна macOS 12.3 или новее.",
          { link: ["WebView2 на сайте Microsoft", WEBVIEW2] },
        ],
      },
      {
        id: "help-notify",
        title: "Как включить или выключить уведомления о новых главах?",
        body: [
          `Откройте «${t.settings}», поставьте или снимите отметку «${t.notify}» и нажмите «${t.save}».`,
          `На Mac нужно ещё ваше разрешение. BookWeave попросит о нём, когда вы закроете окно, а в списке будет работа, которую он отслеживает, или когда вы нажмёте «${t.save}» в настройках. Вопрос macOS появится справа вверху экрана: наведите на него мышь, нажмите «Параметры» и выберите «Разрешить». Если вы отказались или не заметили вопрос, уведомления можно разрешить позже: «Системные настройки» > «Уведомления» > BookWeave.`,
          `О каждой главе BookWeave сообщает один раз. Уведомления не будет, если вы сами нажали «${t.check}», если в это время смотрите на список или если автор только исправил или удалил главу. Когда новые главы выходят сразу у нескольких работ, уведомление одно на всех.`,
          "Кроме того, на значке BookWeave появляется точка. Она видна и без уведомлений и исчезает, когда вы откроете окно.",
          "Уведомления не приходят, хотя включены? Посмотрите, не включён ли на компьютере режим «Не беспокоить».",
        ],
      },
      {
        id: "help-gone",
        title: "Что будет с книгой, если работу или главы удалят с сайта?",
        body: [
          "Книга останется у вас. BookWeave сам не удаляет сохранённые главы, даже если их больше нет на AO3: они остаются в книге и после обновления. Рядом с работой будет написано, сколько глав удалено.",
          "Если автор исправил главу, после обновления в книге будет новый текст. Прежний BookWeave хранит у себя, но показать его пока не может. Он есть и в книгах, которые вы скачали раньше.",
        ],
      },
      {
        id: "help-remove",
        title: "Как убрать работу из списка?",
        body: [
          `Нажмите «${t.removeLoaded}» под описанием работы. BookWeave спросит ещё раз; чтобы подтвердить, нажмите «${t.removeYes}».`,
          "Вместе с работой удалятся все её сохранённые главы и книга внутри BookWeave. Вернуть их нельзя, а глав, которых уже нет на AO3, не будет и при новой загрузке. Если они вам дороги, сначала скачайте книгу: скачанные файлы BookWeave не трогает. Работа останется в запасных копиях, сделанных раньше. Это и ваши копии, и те, которые BookWeave иногда делает сам, когда обновляется: они лежат в папке backups внутри папки BookWeave.",
          `Если вы просто не хотите следить за новыми главами, нажмите «${t.unfollow}»: книга останется в списке.`,
        ],
      },
      {
        id: "help-adult",
        title: "Как добавить работу для взрослых?",
        body: [
          "Перед такой работой AO3 спрашивает, согласны ли вы её видеть. BookWeave ответит за вас, только если вы это разрешите.",
          `Откройте «${t.settings}», отметьте «${t.adult}» и нажмите «${t.save}». Или нажмите «${t.allowAdult}» рядом с работой, которая ждёт разрешения, а затем «${t.adultYes}». Разрешение действует для всех работ, которые вы добавили, и его можно снять в настройках.`,
          "Для скачанного файла разрешение не нужно.",
        ],
      },
      {
        id: "help-registered",
        title: "Как добавить работу, которую видят только зарегистрированные пользователи?",
        body: [
          "Только файлом. Войдите на AO3 в своём браузере, скачайте работу как «HTML» и добавьте файл в BookWeave.",
          "Сам BookWeave не входит в ваш аккаунт и не спрашивает пароль. Поэтому и новых глав такой работы он не увидит: когда они выйдут, скачайте и добавьте файл ещё раз.",
        ],
      },
      {
        id: "help-refused",
        title: "Файл или ссылка не добавляется. Что не так?",
        body: [
          "BookWeave объясняет причину в сообщении. Чаще всего дело в одном из этого:",
          {
            list: [
              "Скачан файл другого вида. В списке под «Download» нужно выбрать «HTML», а не «EPUB» или «PDF».",
              "Вместо файла для скачивания сохранена сама страница сайта. Нужен файл, который даёт «Download» над текстом.",
              "Ссылка ведёт на серию, автора или другой сайт. Нужен адрес самой работы на AO3, например archiveofourown.org/works/123.",
            ],
          },
        ],
      },
      {
        id: "help-answer",
        title: "BookWeave спрашивает, какие это главы. Что ответить?",
        body: [
          `Так бывает, когда главы сильно изменились и BookWeave не может сам понять, новые они или прежние. Если рядом с работой написано «${t.needsAnswer}», нажмите «${t.answer}»; для файла вопрос появится сразу. BookWeave покажет начало каждой такой главы и сохранённые главы, на которые она похожа.`,
          `Если это та же глава с другим текстом, выберите сохранённую. Если нет, выберите «${t.isNew}». Пока вы не ответили, в книге ничего не меняется.`,
        ],
      },
      {
        id: "help-copy",
        title: "На телефоне или читалке осталась старая версия книги. Почему?",
        body: [
          "Там лежит копия файла, и BookWeave не может её изменить. После обновления скачайте книгу ещё раз и перенесите её так же, как в первый раз.",
          "Программа для чтения может показать обе версии рядом. Прежде чем удалять старую, посмотрите, нет ли в ней ваших закладок и заметок: в новую они могут не перейти.",
        ],
      },
      {
        id: "help-pictures",
        title: "Почему в книге нет картинок или вместо них ссылки?",
        body: [
          "Картинки приходят позже текста. Книга готова сразу, и вместо картинок в ней пока описания и ссылки. Когда картинки загрузятся, BookWeave соберёт книгу ещё раз, сам.",
          `Если книгу вы скачали раньше, картинок в вашем файле нет. У такой книги появится пометка «${t.pictures.changed}»: скачайте её ещё раз.`,
          "Некоторые картинки загрузить нельзя: например, их уже удалили с сайта, где они лежали. Они могут не загрузиться и через прокси или программу VPN. Тогда в книге останутся описание и ссылка. Если дело в связи или в сайте картинки, BookWeave попробует ещё раз, когда вы обновите работу. Картинка, которая уже попала в книгу, останется в ней, даже если потом исчезнет с сайта.",
          "В книге может быть не больше 300 картинок, и очень большие BookWeave уменьшает, чтобы книгу можно было отправить на читалку. Вместо движущейся картинки в книге будет неподвижная.",
          "Картинки обычно лежат не на AO3, а на других сайтах, которые выбрал автор. BookWeave скачивает каждую один раз. Тот сайт видит, что картинку запросила программа BookWeave, и адрес вашего подключения к интернету, как при открытии любой страницы. Какую работу вы читаете и кто вы, BookWeave ему не сообщает.",
          `Если вы не хотите, чтобы BookWeave обращался к этим сайтам, нажмите «${t.settings}» и снимите отметку «${t.pictures.load}» и нажмите «${t.save}». Картинки, которые уже есть в книгах, останутся.`,
        ],
      },
      {
        id: "help-cover",
        title: "Откуда у книги обложка?",
        body: [
          "Если автор поместил картинку в самом начале первой главы, BookWeave предложит сделать её обложкой: покажет рядом картинку и свой рисунок, а вы выберете. Это бывает через несколько секунд после того, как книга готова. Широкая картинка войдёт в обложку целиком, на тёмном фоне.",
          `Передумать можно в любой момент: нажмите «${t.cover}» под названием книги. После выбора книга собирается заново, поэтому скачайте её ещё раз. Ваш выбор сохранится и после обновлений. Если автор потом поставит другую картинку, у книги появится пометка «${t.coverNew}».`,
          "Если картинки нет или она не загрузилась, обложку рисует сам BookWeave: название, автор и переплетённые нити на тёмном фоне. Цвет и узор у каждой работы свои и после обновлений не меняются.",
          "В тексте книги эта картинка тоже останется, на том месте, где её поместил автор. Откуда BookWeave берёт картинки и как это выключить, написано в предыдущем ответе.",
          "Если название или имя автора написано, например, по-китайски или по-арабски, на рисунке BookWeave его не будет: таких букв у него нет. В самой книге всё останется как есть.",
          `У книг, собранных самой первой версией BookWeave, обложки сначала нет. Когда в книгу придут картинки автора из текста, обложка появится вместе с ними. Если картинок нет или они не загрузились, нажмите рядом с работой «${t.update}» или ещё раз добавьте скачанный файл: BookWeave соберёт книгу с обложкой. Потом скачайте книгу ещё раз.`,
        ],
      },
      {
        id: "help-folder",
        title: "Где хранятся книги и как сделать запасную копию?",
        body: [
          "Сохранённые работы и готовые книги лежат вместе, в одной папке. Чтобы открыть её на Mac, выберите в Finder «Переход» > «Переход к папке» и вставьте:",
          { place: MAC_FOLDER },
          "В Windows вставьте в адресную строку Проводника:",
          { place: WINDOWS_FOLDER },
          `Чтобы сделать копию, выберите в меню значка «Завершить» и скопируйте папку BookWeave целиком, например на внешний диск. Чтобы вернуть книги из копии, снова завершите BookWeave. Папку BookWeave, которая сейчас лежит на этом месте, переименуйте, не удаляя, и только потом положите рядом с ней копию. Копия должна называться BookWeave. В копии не будет того, что вы добавили или обновили после неё. Если потом рядом с работой появится «${t.build}», нажмите эту кнопку.`,
          `Не меняйте и не удаляйте в ней отдельные файлы. Чтобы получить книгу для чтения, нажмите «${t.download}».`,
        ],
      },
      {
        id: "help-new-version",
        title: "Как обновить сам BookWeave?",
        body: [
          "Когда выходит новая версия, над списком книг появляется кнопка «Обновить до …», а в меню значка – строка «Есть новая версия …». Нажмите кнопку: BookWeave скачает новую версию, проверит её, закроется и откроется снова. Обычно это занимает минуту-две.",
          "Работы, книги и настройки останутся на месте, а загрузки из очереди продолжатся. Если в этот момент загружается работа, BookWeave сначала закончит с ней. Без вашего нажатия ничего не скачивается. Какая версия у вас, написано в меню значка.",
          "Если BookWeave напишет, что не может обновить себя, замените его сами:",
          {
            steps: [
              "Скачайте новую версию со страницы выпусков.",
              "Выберите в меню значка «Завершить».",
              "На Mac откройте скачанный файл, в появившемся окне перетащите BookWeave на папку «Программы» и выберите «Заменить». В Windows извлеките папку BookWeave из скачанного файла и замените ею прежнюю.",
              "Откройте BookWeave. Система может снова предупредить, что не знает, кто его сделал, как при первом запуске.",
            ],
          },
          { link: ["Страница выпусков BookWeave", RELEASES] },
        ],
      },
      {
        id: "help-uninstall",
        title: "Как удалить BookWeave?",
        body: [
          {
            steps: [
              "Если в меню значка отмечено «Запускать вместе с компьютером», снимите отметку.",
              `В Windows откройте «${t.settings}», снимите отметку «${t.notify}» и нажмите «${t.save}». Тогда в Windows не останется записи для уведомлений.`,
              "Выберите там же «Завершить».",
              "На Mac удалите BookWeave из папки «Программы», в Windows удалите папку, где он лежит.",
            ],
          },
          "Сохранённые работы при этом останутся на компьютере. Если они вам больше не нужны, удалите и папку с ними. Вернуть их без запасной копии будет нельзя, в том числе главы, которых уже нет на сайте.",
          { link: ["Где эта папка и как сделать копию", "#help-folder"] },
        ],
      },
      {
        id: "help-language",
        title: "Как сменить язык?",
        body: [`Нажмите «${t.settings}», выберите язык и нажмите «${t.save}». Уведомления о новых главах будут на том же языке. Меню значка всегда на языке системы: по-русски, если она на русском, иначе по-английски.`],
      },
      {
        id: "help-not-yet",
        title: "Что пока не работает?",
        body: [
          "BookWeave – новая программа. Загрузка по ссылке с самого сайта AO3 работает, но пробовали её пока мало, а с работами для взрослых ещё ни разу. Если она не получается, добавьте работу файлом.",
          "Пока нельзя:",
          {
            list: [
              "добавлять работы с Фикбука;",
              "отслеживать серии, авторов и метки (теги) – только отдельные работы;",
              "передавать книги в Calibre, программу для домашней библиотеки.",
            ],
          },
        ],
      },
    ],
  },
});

const en = (t) => ({
  title: "Help",
  back: "To my books",
  showAll: "Open all answers",
  hideAll: "Close all answers",
  newTab: "opens in the browser",
  manual: {
    id: "help-manual",
    title: "How to use BookWeave",
    about: "BookWeave makes one book of a work on the Archive of Our Own (AO3) and adds to it when new chapters come out.",
    parts: [
      {
        id: "help-link",
        title: "Add a work by its link",
        body: [
          {
            steps: [
              "Open the work on AO3 and copy its address from the address bar of the browser.",
              `Paste the address into the field “${t.link}” and press “${t.addLink}”.`,
              "Wait. The work is in the list at once, and its title appears when AO3 answers.",
            ],
          },
          "Sometimes loading takes a few minutes, sometimes a few hours. You do not have to watch, but BookWeave has to keep running and the computer has to stay on.",
          "From then on BookWeave looks for new chapters of this work by itself.",
        ],
      },
      {
        id: "help-file",
        title: "Or add a downloaded file",
        body: [
          "This is faster: you do not have to wait for AO3 to answer.",
          {
            steps: [
              "Open the work on AO3.",
              "Press “Download” above the text and choose “HTML”, the name of one kind of file. BookWeave does not read the other kinds.",
              `Press “${t.addFile}” and choose the downloaded file. You can also simply drop it on BookWeave.`,
            ],
          },
          `BookWeave does not look for new chapters of such a work by itself. If you want it to, press “${t.follow}” beside the work.`,
        ],
      },
      {
        id: "help-update",
        title: "See what is new",
        body: [
          `While BookWeave is running, it checks the works it follows about once a day, and complete ones once a month. When new chapters are out on AO3, you see beside the work, for example, “${t.onSite.new(2)}”.`,
          {
            steps: [
              `Press “${t.update}”. BookWeave loads the work and builds the book again, with all chapters.`,
              `If you have downloaded the book before, it then says “${t.added(2)}” instead. Press that to see which ones.`,
              "Download the book again. The file you downloaded earlier does not change by itself.",
            ],
          },
          `If you do not want to wait for the next check, press “${t.check}”. A work that you added as a file can also be updated without loading it from the site: download a new file from AO3 and add it. You do not get a second book, the one you have is updated.`,
          "When a check finds new chapters, BookWeave sends you a notification, even while its window is closed. Click it, and the list opens at this work.",
          { link: ["About notifications", "#help-notify"] },
        ],
      },
      {
        id: "help-read",
        title: "Download the book and open it",
        body: [
          `Press “${t.download}”. The book is saved in the folder “Downloads”. The file has the name of the work and its author. A tick and the words “${t.file.there}” appear beside the button. To see the file, press “${t.showFile}”.`,
          "What comes next depends on where you read:",
          {
            more: "On a computer",
            body: [
              "On a Mac, double-click the file: it opens in the app Books.",
              "On Windows you need a program for reading. Thorium Reader, for example, is free.",
              { link: ["The site of Thorium Reader", THORIUM] },
            ],
          },
          {
            more: "On an iPhone or iPad",
            body: [
              "If you have a Mac, open the book there in the app Books. It also appears on your iPhone or iPad if both devices use the same Apple Account and iCloud is turned on for Books.",
              "From a computer with Windows:",
              {
                steps: [
                  "Open icloud.com/iclouddrive in the browser and sign in to your Apple Account.",
                  "Drag the file of the book into the window.",
                  "On the iPhone or iPad, open the app Files, find the book in iCloud Drive and tap it. It opens in Books.",
                ],
              },
              { link: ["Apple: how to turn on iCloud for Books", APPLE("en-us")] },
            ],
          },
          {
            more: "On an Android phone or tablet",
            body: [
              "One way is the app Google Play Books. It needs a Google account.",
              {
                steps: [
                  "On the computer, open play.google.com/books and sign in to your Google account.",
                  "In your library, press “Upload files” and choose the file of the book.",
                  "On the phone, open Play Books with the same account. The book is in the library, among the uploads.",
                ],
              },
              { link: ["Google: how to upload your own books", GOOGLE("en")] },
            ],
          },
          {
            more: "On a Kindle",
            body: [
              {
                steps: [
                  "On the computer, open the page Send to Kindle and sign in to your Amazon account, the same one as on the Kindle.",
                  "Add the file of the book and send it. The file can have up to 200 MB.",
                  "The book arrives on the Kindle when it is connected to the internet.",
                ],
              },
              { link: ["Send to Kindle", KINDLE] },
            ],
          },
          {
            more: "On a Kobo or PocketBook",
            body: [
              {
                steps: [
                  "Connect the e-reader to the computer with a cable.",
                  "Confirm the connection on the screen of the e-reader: on a Kobo this is “Connect”, on a PocketBook “PC-Link”.",
                  "The e-reader appears on the computer as another drive. Copy the file of the book to it.",
                  "Eject the drive safely and unplug the cable.",
                ],
              },
              { link: ["Kobo: how to add your own books", KOBO] },
            ],
          },
        ],
      },
      {
        id: "help-close",
        title: "Close BookWeave and open it again",
        body: [
          "You can close the window of BookWeave at any time: the program itself keeps running. Its icon, an open book, is at the top of the screen on a Mac, in the menu bar, and at the bottom on Windows, beside the clock.",
          {
            list: [
              "To return to your books, press the icon and choose “Open BookWeave”. Or simply open BookWeave once more, like any application.",
              "To stop the program, choose “Quit” there. Your books and settings stay, and a loading that was interrupted goes on after the next start.",
              "To start it again, open BookWeave like any other application.",
              "To have it start by itself when you turn on the computer and log in, choose “Start with the computer”. On a Mac this needs macOS 13 or newer, and BookWeave has to be in the Applications folder.",
            ],
          },
        ],
      },
    ],
  },
  questions: {
    id: "help-questions",
    title: "Questions and answers",
    parts: [
      {
        id: "help-epub",
        title: "What is an EPUB, and what opens it?",
        body: [
          "An EPUB is an electronic book in one file. Its text fits itself to the size of the screen, and you can make the letters larger. You can read it on a phone, a tablet, a computer or an e-reader, without the internet.",
          "On an iPhone, iPad or Mac the app Books opens such files. There are ways for other devices too.",
          { link: ["How to open the book on your device", "#help-read"] },
        ],
      },
      {
        id: "help-slow",
        title: "Why does loading take so long? May I close the window?",
        body: [
          "You may close the window. The program has to keep running, and the computer must not sleep: nothing is loaded while it does.",
          "AO3 is often overloaded and then refuses programs. BookWeave waits and tries again by itself: first after 15 minutes, then less and less often. The time of the next attempt is shown above the list of books. So as not to disturb the site, BookWeave opens one of its pages at a time, with a pause of about a minute, and at most a hundred a day. If AO3 refuses for more than a week, BookWeave stops trying and tells you.",
          "If you need the book now, add it as a downloaded file.",
        ],
      },
      {
        id: "help-private",
        title: "Can others see my books?",
        body: [
          "The program and all your books are on this computer, not on the internet. BookWeave cannot be opened from another computer or from a phone.",
          "Your books can be seen by somebody who uses this computer with your user account or manages it as an administrator. On the internet BookWeave calls AO3, to check and load the works you have added. It also calls GitHub, where it is published: when it starts and once a day it asks whether a new version is out, and it downloads one only when you press the button. It tells GitHub nothing about you or your books. If a work has pictures, BookWeave downloads them from the sites they are on: more under “Why does the book have no pictures, or links instead?”.",
        ],
      },
      {
        id: "help-icon",
        title: "Where is the icon of BookWeave? I cannot see it",
        body: [
          "You do not need the icon to return to your books: open BookWeave once more, like any application. You do not get a second program, the one that is already running opens.",
          {
            list: [
              "On a Mac the icon is at the top of the screen, on the right. In the Dock you see BookWeave only while its window is open. If there are many icons, it may not fit: close other programs that have icons there. On newer versions of macOS, also look in System Settings > Menu Bar: under “Allow in the Menu Bar”, BookWeave has to be turned on.",
              "On Windows the icon is at the bottom right, beside the clock. It may be hidden: press the arrow there. You can drag it from the small window that opens to the clock, and it stays in sight.",
            ],
          },
        ],
      },
      {
        id: "help-no-answer",
        title: "It says “BookWeave does not answer” or “No access”. What can I do?",
        body: [
          "Close BookWeave and open it again, like any application or with its icon. Nothing has happened to your books.",
          "If that does not help, choose “Quit” in the menu of the icon and start BookWeave again.",
          "If BookWeave is open in your browser, close this tab. A bookmark to it does not help: the address is another one after each start.",
        ],
      },
      {
        id: "help-browser",
        title: "Why did BookWeave open in the browser and not in its own window?",
        body: [
          "Its own window could not be shown on this computer. The message that appeared at the opening named the reason. In the browser BookWeave can do the same, and your books are still kept only on this computer. A book you download goes where the other files from your browser go.",
          "On Windows the window needs Microsoft's component WebView2, which is usually there. If it is missing, install it from Microsoft's page, quit BookWeave in the menu of its icon and start it again. On a Mac the window needs macOS 12.3 or newer.",
          { link: ["WebView2 on Microsoft's site", WEBVIEW2] },
        ],
      },
      {
        id: "help-notify",
        title: "How do I turn notifications about new chapters on or off?",
        body: [
          `Open “${t.settings}”, set or take away the tick at “${t.notify}” and press “${t.save}”.`,
          `On a Mac your permission is needed too. BookWeave asks for it when you close the window while there is a work in the list that it follows, or when you press “${t.save}” in the settings. The question of macOS appears at the top right of the screen: point at it with the mouse, click Options and choose Allow. If you refused or missed it, you can allow notifications later in System Settings > Notifications > BookWeave.`,
          `BookWeave tells you about each chapter once. There is no notification when you pressed “${t.check}” yourself, when you are looking at the list at that moment, or when the author has only corrected or deleted a chapter. When several works have new chapters at about the same time, there is one notification for all of them.`,
          "Besides, a dot appears on the icon of BookWeave. It is there without notifications too, and goes away when you open the window.",
          "They are on, but none come? See whether the computer is set to “Do not disturb”.",
        ],
      },
      {
        id: "help-gone",
        title: "What happens to the book when the work or chapters are deleted from the site?",
        body: [
          "You keep the book. BookWeave does not delete saved chapters on its own, even when AO3 no longer has them: they stay in the book, also after an update. Beside the work you see how many chapters were removed.",
          "When the author has corrected a chapter, the book has the new text after an update. BookWeave keeps the earlier one but cannot show it yet. It is also in the books you downloaded before.",
        ],
      },
      {
        id: "help-remove",
        title: "How do I remove a work from the list?",
        body: [
          `Press “${t.removeLoaded}” below the description of the work. BookWeave asks once more; to confirm, press “${t.removeYes}”.`,
          "All saved chapters of the work and the book inside BookWeave are deleted with it. You cannot get them back, and chapters that are no longer on AO3 will not come with a new loading either. If you care about them, download the book first: BookWeave does not touch downloaded files. Backup copies made earlier keep the work too: yours, and those BookWeave sometimes makes itself when it is updated, in the folder backups inside its own folder.",
          `If you only do not want to follow new chapters, press “${t.unfollow}”: the book stays in the list.`,
        ],
      },
      {
        id: "help-adult",
        title: "How do I add a work for adults?",
        body: [
          "Before such a work AO3 asks whether you are willing to see it. BookWeave answers for you only if you allow it.",
          `Open “${t.settings}”, tick “${t.adult}” and press “${t.save}”. Or press “${t.allowAdult}” beside a work that waits for your permission, and then “${t.adultYes}”. The permission holds for all works you have added, and you can take it back in the settings.`,
          "A downloaded file needs no permission.",
        ],
      },
      {
        id: "help-registered",
        title: "How do I add a work that only registered users can see?",
        body: [
          "Only as a file. Log in to AO3 in your own browser, download the work as “HTML” and add the file to BookWeave.",
          "BookWeave itself does not log in to your account and does not ask for your password. So it does not see new chapters of such a work either: when they come out, download the file and add it again.",
        ],
      },
      {
        id: "help-refused",
        title: "A file or a link is not accepted. What is wrong?",
        body: [
          "BookWeave gives the reason in a message. Most often it is one of these:",
          {
            list: [
              "The file is of another kind. In the list under “Download”, choose “HTML”, not “EPUB” or “PDF”.",
              "The page of the site itself was saved, not the file for downloading. You need the file that “Download” above the text gives.",
              "The link leads to a series, an author or another site. You need the address of the work itself on AO3, for example archiveofourown.org/works/123.",
            ],
          },
        ],
      },
      {
        id: "help-answer",
        title: "BookWeave asks which chapters these are. What should I answer?",
        body: [
          `This happens when chapters have changed a lot and BookWeave cannot tell whether they are new or earlier ones. If it says “${t.needsAnswer}” beside the work, press “${t.answer}”; for a file the question comes at once. BookWeave shows how each of them begins, and the saved chapters it could be.`,
          `If it is the same chapter with another text, choose the saved one. If not, choose “${t.isNew}”. Until you answer, nothing in the book changes.`,
        ],
      },
      {
        id: "help-copy",
        title: "My phone or e-reader still has the old version of the book. Why?",
        body: [
          "It has a copy of the file, and BookWeave cannot change that. After an update, download the book again and transfer it the same way as the first time.",
          "The program for reading may show both versions side by side. Before you delete the old one, look whether your bookmarks and notes are in it: they may not be in the new one.",
        ],
      },
      {
        id: "help-pictures",
        title: "Why does the book have no pictures, or links instead?",
        body: [
          "Pictures come later than the text. The book is ready at once, and for now it has descriptions and links in place of the pictures. When the pictures are there, BookWeave builds the book once more by itself.",
          `If you downloaded the book before that, your file has no pictures. Such a book gets the mark “${t.pictures.changed}”: download it again.`,
          "Some pictures cannot be loaded, for example because they were deleted from the site they were on. They may also fail to load through a proxy or a VPN program. Then the description and the link stay in the book. If the connection or the picture’s site is to blame, BookWeave tries again when you update the work. A picture that is in the book stays there, even if it vanishes from its site later.",
          "A book can have at most 300 pictures, and BookWeave makes very large ones smaller, so that the book can be sent to an e-reader. In place of a moving picture the book has a still one.",
          "Pictures are usually not on AO3 but on other sites that the author has chosen. BookWeave downloads each one once. That site sees that the program BookWeave has asked for the picture, and the address of your internet connection, as with any page you open. BookWeave does not tell it which work you read or who you are.",
          `If you do not want BookWeave to call these sites, press “${t.settings}” and clear “${t.pictures.load}”, then press “${t.save}”. The pictures already in your books stay.`,
        ],
      },
      {
        id: "help-cover",
        title: "Where does the cover of a book come from?",
        body: [
          "If the author has put a picture at the very beginning of the first chapter, BookWeave offers it as the cover: it shows the picture beside its own drawing, and you choose. This happens a few seconds after the book is ready. A wide picture is put on the cover as a whole, on a dark ground.",
          `You can change your mind at any time: press “${t.cover}” below the title of the book. After your choice the book is built anew, so download it again. Your choice stays after updates. If the author puts another picture there later, the book gets the mark “${t.coverNew}”.`,
          "If there is no picture, or it could not be loaded, BookWeave draws the cover itself: the title, the author and interwoven threads on a dark ground. Each work has its own colour and pattern, and they stay the same after updates.",
          "The picture also stays in the text of the book, where the author has put it. Where BookWeave gets pictures from, and how to switch this off, is in the answer before this one.",
          "A title or a name written in Chinese or Arabic, for example, is missing on BookWeave’s drawing, because it does not have those letters. In the book itself everything stays as it is.",
          `Books made by the very first version of BookWeave have no cover at first. When the author’s pictures come into the text, the cover comes with them. If there are no pictures, or they could not be loaded, press “${t.update}” beside the work or add the downloaded file again: BookWeave builds the book with a cover. Then download the book again.`,
        ],
      },
      {
        id: "help-folder",
        title: "Where are the books kept, and how do I make a backup copy?",
        body: [
          "The saved works and the finished books are together in one folder. To open it on a Mac, choose Go > Go to Folder in the Finder and paste:",
          { place: MAC_FOLDER },
          "On Windows, paste into the address bar of File Explorer:",
          { place: WINDOWS_FOLDER },
          `To make a copy, choose “Quit” in the menu of the icon and copy the whole folder BookWeave, for example to an external drive. To get the books back from the copy, quit BookWeave again. Rename the folder BookWeave that is there now, without deleting it, and only then put the copy beside it. The copy has to be called BookWeave. The copy does not have what you added or updated after making it. If “${t.build}” then appears beside a work, press it.`,
          `Do not change or delete single files in it. To get a book for reading, press “${t.download}”.`,
        ],
      },
      {
        id: "help-new-version",
        title: "How do I update BookWeave itself?",
        body: [
          "When a new version is out, the button “Update to …” appears above the list of books, and the line “New version available: …” in the menu of the icon. Press the button: BookWeave downloads the new version, checks it, closes and opens again. This usually takes a minute or two.",
          "Your works, books and settings stay where they are, and what waits to be loaded goes on. If a work is being loaded at that moment, BookWeave finishes that first. Nothing is downloaded before you press the button. Which version you have is shown in the menu of the icon.",
          "If BookWeave says that it cannot update itself, replace it yourself:",
          {
            steps: [
              "Download the new version from the releases page.",
              "Choose “Quit” in the menu of the icon.",
              "On a Mac, open the downloaded file, drag BookWeave onto the Applications folder in the window that appears and choose “Replace”. On Windows, extract the folder BookWeave from the downloaded file and replace the old one with it.",
              "Open BookWeave. The system may warn once more that it does not know who made it, as at the first start.",
            ],
          },
          { link: ["The releases page of BookWeave", RELEASES] },
        ],
      },
      {
        id: "help-uninstall",
        title: "How do I remove BookWeave?",
        body: [
          {
            steps: [
              "If “Start with the computer” is ticked in the menu of the icon, take the tick away.",
              `On Windows, open “${t.settings}”, take away the tick at “${t.notify}” and press “${t.save}”. Then no entry for notifications stays in Windows.`,
              "Choose “Quit” there.",
              "On a Mac, delete BookWeave from the Applications folder; on Windows, delete the folder it is in.",
            ],
          },
          "The saved works stay on the computer. If you do not need them any more, delete their folder too. Without a backup copy you cannot get them back, nor the chapters that are no longer on the site.",
          { link: ["Where this folder is, and how to make a copy", "#help-folder"] },
        ],
      },
      {
        id: "help-language",
        title: "How do I change the language?",
        body: [`Press “${t.settings}”, choose the language and press “${t.save}”. Notifications about new chapters have the same language. The menu of the icon always follows the system: Russian if the system is in Russian, otherwise English.`],
      },
      {
        id: "help-not-yet",
        title: "What does not work yet?",
        body: [
          "BookWeave is a new program. Loading by link from the real site of AO3 works, but it has not been tried much yet, and never with a work for adults. If it fails, add the work as a file.",
          "For now you cannot:",
          {
            list: [
              "add works from Ficbook;",
              "follow series, authors or tags, only single works;",
              "hand books over to Calibre, a program for a library at home.",
            ],
          },
        ],
      },
    ],
  },
});

export const HELP = { ru, en };
