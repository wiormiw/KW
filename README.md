# KW

Simply notes the way I prefer them. Designed for my own devices: a KDE Plasma desktop and an Android phone.

![KW on the desktop, with a note about a weekend trip](docs/images/desktop.webp)

<p>
<img src="docs/images/phone-home.webp" width="24%" alt="The start page on the phone: the teacher, the garden of this week, and the notes">
<img src="docs/images/phone-note.webp" width="24%" alt="A note with a checklist, numbers and formats">
<img src="docs/images/phone-ask.webp" width="24%" alt="Ask: find something in the notes, or let an AI write a new one">
<img src="docs/images/phone-dark.webp" width="24%" alt="The start page in the dark theme">
</p>

![KW on the desktop in the dark theme, with the garden](docs/images/desktop-dark.webp)

- **Labels**: Knowledge, Slice of Life, Task and Goals to start with. Add your own, each with a description, a color, and other words that Ask understands. A label can have tick boxes and due dates.
- **Text like in Google Docs**: fonts, sizes, colors, highlights, headings, checklists, numbers in six formats, links, line spacing, a format painter, and the same keys.
- **A garden**: each day with a note grows a sprout, each finished task a flower. The teacher keeps count of the days in a row.
- **Ask**: "What are my tasks for 2027?", "what is overdue", "tugas minggu ini". It works without AI.
- **Write a note with AI**, if you want: "a recipe for a Japanese omelette", "a plan to save 10 million rupiah this year". You get a normal note with steps and a checklist. It needs a provider, see below.
- **Excel**: export all notes or some labels, edit them, import them. KW shows what changes before it changes anything.
- **Wi-Fi sync** between the phone and the PC, encrypted, with a QR code to pair.
- **Plasma applet**: your open tasks and a quick note.
- Dark, light and system theme.

What was decided, and why: [docs/decisions.md](docs/decisions.md).

## Install

Ready-made files are in [Releases](https://github.com/wiormiw/KW/releases): an APK for the phone, and the programs for a desktop with Arch or CachyOS. Unpack those and run `deploy/install.sh`.

### Build it on the desktop

Needs Rust, Node, pnpm, `webkit2gtk-4.1` and Plasma 6. On Arch and CachyOS:

```sh
sudo pacman -S --needed rust nodejs pnpm webkit2gtk-4.1 base-devel
deploy/install.sh
```

It installs for your user only, into `~/.local`. Run it again to update. `deploy/install.sh --remove` removes the programs and keeps the notes.

Then right click on the panel, choose "Add Widgets", and look for KW.

## Connect a phone

1. Let your home network reach the PC, if a firewall is on. Use the address range of your own network:
   ```sh
   sudo ufw allow from 192.168.1.0/24 to any port 47800
   ```
2. On the PC: Settings, "Connect a phone".
3. On the phone: Settings, "Scan the code".

## Keys

| Key | |
|---|---|
| `Ctrl+N` | New note |
| `Ctrl+K` | Search |
| `↑` `↓` | Move through the list |
| `Esc` | Close the note |
| `Ctrl+B` `Ctrl+I` `Ctrl+U` | Bold, italic, underline |
| `Ctrl+Alt+1` to `4`, `Ctrl+Alt+0` | Heading, normal text |
| `Ctrl+Shift+7` `8` `9` | Numbers, bullets, checklist |
| `Tab` `Shift+Tab` | Deeper or higher in a list |
| `Ctrl+Shift+L` `E` `R` `J` | Left, center, right, justify |
| `Ctrl+Shift+.` `Ctrl+Shift+,` | Bigger, smaller |
| `Ctrl+K` in the text | Link |
| `Ctrl+\` | Clear the format |

Notes save while you type.

## AI provider

Optional, in Settings. Each one that speaks the OpenAI format works:

| | Address | Needs |
|---|---|---|
| Ollama | `http://localhost:11434/v1` | Nothing. It is free and stays on your PC |
| Claude | `https://api.anthropic.com/v1` | A key from the [Claude Console](https://platform.claude.com/). Claude Pro does not include the API |
| OpenRouter, Gemini, Groq | a button in Settings | A key from them |

"Write a note" sends your request and your labels with their descriptions, and no notes. "Ask" sends the notes that it found, and only when you press the button for a summary.

## The `kw` command

```sh
kw add --label Task "Renew the SIM card"
kw ask "what is overdue"
kw help
```

## Where things are

| | |
|---|---|
| Notes | `~/.local/share/kw/kw.db` (SQLite) |
| Backups, one before each import | `~/.local/share/kw/backups/` |
| AI key | KWallet, the Android Keystore or the iOS Keychain |

```
src/kw-core     notes, labels, search, merge, Excel, sync, Ask
src/kw-cli      the kw command, also used by the applet and the sync service
app/            the app for desktop and Android: Svelte in src/, Tauri in src-tauri/
applet/         the Plasma applet
deploy/         install script, menu entry, systemd service
```

## How fast

Measured on 2027-01-01, on a laptop with a Ryzen (Cezanne). The phone is an emulator on that laptop (Android 16, its GPU), not a real phone.

| | |
|---|---|
| Desktop, from start to window | 0.3 s, the first time 0.65 s |
| Android, cold start to the list of notes | about 1.1 s |
| Search in 3000 notes, from key to list (browser, sample data) | about 0.1 s |
| `kw applet`, which the applet calls | 2 to 3 ms |
| Size | desktop 26 MB, APK 23 MB |

## Work on it

```sh
cargo test                          # the rules, without a screen
cd app && pnpm install
pnpm check && pnpm test
pnpm tauri dev                      # the app
```

`KW_DATA=/some/folder` makes the app and the command use other notes than your own.

### Android

Needs JDK 17 to 25, the Android SDK, NDK 29, and Rust from rustup with the target `aarch64-linux-android`. Set `JAVA_HOME`, `ANDROID_HOME` and `NDK_HOME`, then:

```sh
cd app && pnpm tauri android build --apk --split-per-abi --target aarch64
```

To sign with your own key, write `app/src-tauri/gen/android/keystore.properties` (git ignores it) with `storeFile`, `password` and `keyAlias`. Keep that key. Android only accepts an update that has the same one.

### iPhone

Needs a Mac with Xcode 26 or newer, Homebrew, rustup, Node and pnpm, and your Apple ID in the settings of Xcode. Then:

```sh
deploy/ios.sh            # build and start it on the iPhone at the cable
deploy/ios.sh --store    # build the .ipa for TestFlight (needs the paid Apple Developer Program)
```

Give the PC a fixed address in your router. On an iPhone, KW cannot search for a PC that got a new one: Apple only allows that with a special permission.

### Release

Raise the version in `Cargo.toml` and `app/src-tauri/tauri.conf.json`, commit, push, and run `deploy/release.sh`. It tests, builds, signs the APK with your key, and publishes both files on GitHub. `--build` stops before publishing.
