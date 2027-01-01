# Notifications about new chapters

`src/follow/announce.rs` decides what is news, `src/tray/notice.rs` shows it. Only the program with its icon does: with `--no-icon`, and so in tests, nobody hears of it.

## What is announced

- New chapters that a check BookWeave makes on its own finds on the site, each chapter once. What is saved, what an earlier check has seen and what was announced before is no news. Announced chapters are kept in `follows.announced` until they are saved, so one that vanishes and comes back is not announced again.
- Not: corrections, chapters that are gone or returned, and what "Check now" finds.
- Not while the window is in front.

What the reader has not seen is one list, in `unread.json` in the data folder, and makes one notification. Two checks are at least [20 minutes](following.md#when-requests-are-made) apart, so a later find renews the notification. It comes with a banner at most once an hour, in between quietly. Opening the window empties the list and takes the notification away.

While the list is not empty the icon has a dot, whatever the user or the system has decided about notifications.

Pressing a notification opens the window with `#new=SITE/ID,…` in its address, and the page brings the first of these works in sight (`web/news.js`). The language is that of the page, which tells it the server (`language` of the [settings](api.md#works-on-their-sites)); before that, the one of the system.

## macOS

Tried on GitHub's machines on 1 January 2027, macOS 26.7:

- An application signed ad hoc may ask for the permission and show notifications with `UNUserNotificationCenter`. It has to be an application with a bundle ID: the bare program would be ended by macOS, so `notice_macos.rs` looks first.
- The permission stays when the application is replaced by one with another ad hoc signature, as an update does.
- A notification stays when the program ends, and a press starts it again. When the application is replaced while it does not run, macOS takes its notification away; the dot stays.
- macOS asks once. If the application ends while the question is open, that counts as a refusal. Then only System Settings help, and the settings of BookWeave say so.
- The question shows "Options" with "Allow" only under the mouse. So BookWeave explains it first, in a message of its own, when the user closes the window and follows at least one work. It does this once (`asked` in `window.json`). Saving the settings of BookWeave with notifications on asks too, as long as macOS has not asked.

## Windows

- Windows takes notifications only from a program with a name of its own (AppUserModelID). Without an installer the name is a key of the user, `HKCU\Software\Classes\AppUserModelId\Simarglok.BookWeave`, with "BookWeave" and the picture `notification.png` in the data folder. Both come with the first notification and go when notifications are switched off. The help tells to do that before deleting BookWeave.
- What Windows itself notes about the name, such as a choice of the user in its settings, is not ours and stays.
- The older way, a message of the icon (`Shell_NotifyIcon`), needs no name, but Windows forgets such a message after a few seconds: it never gets to the notification centre, and under "Do not disturb" nobody sees it. So it is not used.
- New chapters change the text of the notification that is there (`UpdateWithTag`). A second one without a banner in its place is not the same: Windows then leaves the first banner standing and does not take it away when asked.
- Only the running program hears of a press. So BookWeave takes its notification away when it ends, and at the start what an interrupted one has left. If the reader has not seen the list yet, the next start puts the notification back quietly. macOS keeps its own.

## Trying it

`tools/notice_check.py` tries it with the finished program on GitHub's machines. Windows there does not always show a banner, though the notification is in its centre (one of four runs on 2 January 2027): the trial then reads it there and sends another. On a computer in use nothing shows notifications under the name of BookWeave but BookWeave itself.
