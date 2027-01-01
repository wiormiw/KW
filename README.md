# KW

Notes for one person, on a KDE Plasma desktop and an Android phone. Local, without a cloud, without a server.

- **Labels**: Knowledge, Slice of Life, Task and Goals to start with. Add your own, each with a description and a color. A label can have tick boxes and due dates.
- **Ask**: "What are my tasks for 2027?", "what is overdue", "tugas minggu ini". It works without AI. An OpenAI-compatible provider is optional, for a written summary.
- **Excel**: export all notes or some labels, edit them, import them. KW shows what changes before it changes anything.
- **Wi-Fi sync** between the phone and the PC, encrypted, with a QR code to pair.
- **Plasma applet**: your open tasks and a quick note.
- Dark, light and system theme.

What was decided, and why: [docs/decisions.md](docs/decisions.md).

## Install on the desktop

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

Notes save while you type.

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
| AI key | KWallet, or the Android Keystore |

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
| Desktop, from start to window | 0.35 to 0.55 s |
| Android, cold start to the list of notes | about 1 s |
| Search in 3000 notes, from key to list (browser, sample data) | about 0.1 s |
| `kw applet`, which the applet calls | 2 to 3 ms |
| Size | desktop 20 MB, APK 17 MB |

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
