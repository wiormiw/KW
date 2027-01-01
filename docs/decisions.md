# What was decided, and why

"(Owner)" marks what the owner asked for. Everything else was the builder's call and is open to change.

## What KW is for

Simply notes the way the owner prefers them, designed for the owner's own devices: a KDE Plasma desktop and an Android phone. (Owner) So:

- One person and two devices. There are no accounts, no sharing and no cloud.
- It fits KDE and Android. The iPhone gets what it needs to build and run (Owner), and no other system is supported.
- When taste and convention disagree, the owner's taste wins.

## The big ones

| Decision | Why | What it costs |
|---|---|---|
| **Rust everywhere. No ASP.NET Core, no MAUI.** | The owner wants one thing: fast and snappy. (Owner) The phone must work without the PC, so search, Excel, merge and sync must run on the phone. A C# service on the PC would mean writing them two times. MAUI also has no stable Linux desktop. | `CSharp-Tips` does not apply. `Rust-Systems-Tips` is used in its place. |
| **No server.** The logic and SQLite are inside each app. | The phone works when the laptop is off, and the other way round. | Two devices have two databases, so they need a merge. |
| **Tauri 2 with Svelte 5** for KDE and Android | One user interface for both. The Android web view gives autocorrect, swipe typing, text handles and screen readers, which Rust toolkits that draw their own text only have in part. | A web view opens a little slower than native views. See the numbers in the README. |
| **Two ways to move notes: Wi-Fi sync and Excel.** No cloud. (Owner) | Sync is for each day. Excel is for backup, for editing in bulk, and for when the devices cannot reach each other. | |

## Structure

It follows `PokemonInHome` where that fits: layers that depend in one direction, clients beside the source, `deploy/`, `docs/`, rules tested without a screen.

| PokemonInHome | KW |
|---|---|
| `Domain`, `Application`, `Infrastructure` | modules of one crate, `src/kw-core`. One database and one user do not need three crates. |
| `Api` | `app/src-tauri`, a thin layer of commands, and `src/kw-cli` |
| `client/` and `mobile/` | `app/`, one client for both |

## Labels

- Four come with KW: Knowledge, Slice of Life, Task and Goals. They can get another name, color, description and words, but they cannot be deleted. (Owner) One that was deleted before comes back.
- Labels that you make can be deleted. Their notes move to another label or stay without one. They are never deleted with the label.

## How a merge works

- Each record has a revision, which is a hash, and a list of the revisions that it replaced. So "newer" does not depend on the clocks of two devices.
- If both sides changed **different fields**, for example a tick here and text there, both changes stay.
- If both sides changed **the text**, the later one keeps the note and the other one becomes a new note, "(other version)". Nothing that somebody typed is lost. Both devices make the same copy, so it does not come two times.
- An edit is stronger than a delete.
- A test lets three devices change, delete and sync in a random order, with 60 different starts, and checks that all are equal at the end.
- Excel uses the same merge. Only there, KW asks: this one, that one, or both.

## Excel

- One sheet for each label. Hidden columns have the id and the history. That is how an edited row finds its note again, and why the same file can be imported many times.
- A missing row does **not** delete a note, because a file can have only some labels.
- Files made by hand work. They need a `Title` or a `Note` column. The sheet name becomes the label.
- A cell holds 32,767 characters. Longer notes continue in hidden columns.
- Text that starts with `=` stays text and never becomes a formula.
- KW makes a backup of the database before each import, and keeps ten, in `backups/` beside it.
- The text of deleted notes is not in the file.

## Sync

- The PC shows a QR code with a random 256-bit key. Both devices then use the Noise protocol with that key. Without it, another device in the same Wi-Fi learns nothing.
- The port (47800) is only open when a phone is paired, or for ten minutes while a code is valid.
- When the router gives the PC a new address, the phone asks the network where it is.
- `kw-sync.service` (systemd, for the user) listens, so the phone can sync while the window is closed.

## Ask

- It works without AI. It understands labels, years, months, "next week", "overdue", "done", and the same in Indonesian. This is plain code and search, not embeddings: the question is short, the notes are few, and it answers at once.
- Each label has "other words", so "tugas" means Task. You can change them in Labels, and they sync. (Owner) A word belongs to one label only: KW refuses "goal" for Slice of Life while Goals has it, or Ask would have to guess. Names count before words.
- When nothing fits, it shows all notes of the label and says that it does. (Owner)
- A provider is optional and speaks the OpenAI format, so Ollama (local and free), Claude, OpenRouter, Gemini and Groq work. (Owner) Notes go out only when the button is pressed.
- The key goes into KWallet, the Android Keystore or the iOS Keychain. (Owner: not in the app config.) If there is no password store, it stays in memory until KW closes, and KW says so.
- A key never goes over plain `http://`, except to this device or the home network.

## Write a note with AI

- It writes new notes, such as a plan or a recipe. (Owner) It gets the request, the labels and the date, and never the other notes.
- The answer is Markdown, which every model can write. KW turns it into a normal note with headings, steps and a checklist, and takes the title, label and due date from it. A table becomes a list, because notes have no tables.
- It is told to state what it assumed, and to say so when a goal is unlikely or risky.
- The note opens at once with "Undo". An answer that was stopped or cut off is not saved by itself.

## Text with formats

- The editor works like Google Docs: the same buttons, the same order, mostly the same keys. (Owner) It is Tiptap, on ProseMirror. It loads 1.5 seconds after the start, or at once when you open a note, so the list comes first.
- Not there: tables, comments, pages, and work with others at the same time.
- A note has its text two times: once plain, for search, Ask, Excel and the applet, and once with the format. The plain text is always made from the other one, in one place, in Rust.
- The fonts are open ones inside the app, so a note looks the same on both devices. Arial, Times New Roman and Courier New are Arimo, Tinos and Cousine, which have the same widths.
- Colors have names, not fixed values, so a red word is readable in both themes.
- In Excel, the format is in a hidden sheet. If you change the text of a note there, that note loses its format, because KW cannot know where it belongs. The preview says so.
- A picture is inside its note, at most 1600 pixels wide or high, so sync, Excel and backups need nothing new. About 20 photos fit in one note. The first sync of a new device holds 128 MB, which is some hundred photos; with more, pictures need their own store.
- KW draws a photo again before it saves it. This removes the place where it was taken. It never loads a picture from the web, because that would tell the server when you read the note.
- In the plain text, a picture is `[image]`. An AI never gets the picture.
- Sync has a new version with formats. A KW from before does not sync with this one: it would drop the formats.
- Pictures did not get a new sync version. (Owner) A KW without pictures still syncs, but shows `[image]` and loses the picture, so update all devices before you add the first one.

## Language

- The app speaks English and Indonesian. (Owner) It starts in the language of the device, and Settings can change it. Each device has its own choice, like the theme.
- The English sentence in the code is the key, and `app/src/lib/id.ts` has the Indonesian one. A test finds the ones that are missing. Rust speaks English, and the app translates its errors.
- Not translated: names of labels, because they are yours and sync, the columns in Excel, the Plasma applet and the `kw` command.

## The garden

- KW should be something that one wants to open. (Owner) So the first page has the teacher and the last seven days.
- A day with something written has a sprout. Each finished note is a flower on the day it was finished first. Ticking it on and off does not make more.
- She talks about what really happened, and does not scold. A day without a note is only bare soil.
- The days sync between the devices, but are not in the Excel file.

## Android

- It targets API 36, not 37. From 37 on, Android wants a permission before an app reaches the home network, and sync does not ask for it yet. This only matters for the Play Store, and KW does not go there.
- No cloud backup of the app's data by Android. The notes leave the phone only through sync or Excel.
- Releases are built on the owner's PC with `deploy/release.sh`, not by GitHub Actions. An Action would need the signing key, and who has that key can publish an update that replaces KW on the phone.
- The splash stays until the notes are drawn, so there is no white flash in the dark theme.

## iPhone

- `deploy/ios.sh` makes the Xcode project again on each Mac, so `gen/apple` is not in git. What KW needs is in `Info.ios.plist`.
- GitHub Actions only checks that it builds for the simulator. It has no signing key.
- iCloud may back up the app's data, unlike on Android. Turn it off for KW in the iPhone settings if the notes must not go there.

## Look

- The colors come from the sprites of Meganium in Gold, Silver and Crystal: leaf `#6BC618`, petal `#E76329` (Gold, Silver) in the light theme, and the magenta of Crystal in the dark theme, lighter so that it can be seen. (Owner: Meganium.)
- It should be playful, most of all on the phone. (Owner) Notes are cards in the color of their label, buttons go down like keys, a finished task opens as a flower. Petals always mean "finished", never decoration.
- Headlines are in Fredoka, which is round. Text stays in Figtree, which is easier to read.
- The logo is a nerd teacher with a flower in her hair, at the chalkboard, in the same colors. (Owner) The source is `app/design/icon.svg`; `pnpm tauri icon design/icon.json` makes all sizes.
- No image of a Pokémon is in the app.
- Rules from `/hallmark`, `/impeccable` and `/unslop`: no dialogs for small things, undo in place of "are you sure?", each control has all its states, both themes meet 4.5:1 for text.

## Not built

Tables in notes, a new size for a picture, reminders, encryption of the database file, and Windows. Nobody asked for them yet.
