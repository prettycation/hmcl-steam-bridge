# HMCL Steam Bridge

Start **Minecraft Java Edition** from your Steam library on Windows x64. Keep using [HMCL](https://github.com/HMCL-dev/HMCL) to sign in, choose an instance, and manage mods. The bridge opens HMCL and stays running until the first game it detects exits. Your existing game directory stays in place.

**One Steam entry opens HMCL.** You still choose the version in HMCL. Steam may count time spent in the launcher. Friend activity, playtime and the in-game overlay depend on Steam and have not been verified with a live account.

## First launch

1. Launch your modded instance once in HMCL to confirm it works. Close the game and HMCL.
2. Download the Windows x64 ZIP from [Releases](https://github.com/prettycation/hmcl-steam-bridge/releases) or [Actions](https://github.com/prettycation/hmcl-steam-bridge/actions). Extract it to a permanent, trusted folder. Open PowerShell there.
3. Run the commands below. Replace the example HMCL path with your own. If detection finds the right launcher, you can omit the path.

```powershell
.\hmcl-steam.exe detect
.\hmcl-steam.exe launch 'D:\Games\Minecraft\HMCL.exe'
```

Choose a version in HMCL and start the game. Look for **Tracking Minecraft PID** in the terminal. Exit Minecraft and check that the terminal returns to the prompt.

## Add Minecraft to Steam

Choose one method.

### Automatic setup

Run `detect` and find the number between `userdata` and `config` for your Steam account. For example, `userdata\12345678\config` gives `12345678`. This is a local account folder number, not a SteamID64. If you cannot identify the account, use manual setup.

**Exit Steam completely from its tray menu** before running this command. Substitute your account number and HMCL path.

```powershell
.\hmcl-steam.exe add 12345678 'D:\Games\Minecraft\HMCL.exe'
```

Restart Steam and press **Play** on **Minecraft**. To change the HMCL path, close Steam and repeat the command from the same bridge location. The bridge updates its launch options in place and keeps the existing app ID, artwork references and tags. An identical command leaves the file unchanged. A conflicting Minecraft entry stops the operation.

### Manual setup

In Steam, select **Games → Add a Non-Steam Game to My Library**, browse to `hmcl-steam.exe`, and add it. Open its properties, rename it **Minecraft**, and enter the following launch options if HMCL needs an explicit path.

```text
launch "D:\Games\Minecraft\HMCL.exe"
```

## Troubleshooting

| Symptom | What to check |
| --- | --- |
| HMCL cannot be found | Pass the full path to the Windows EXE. Detection checks the command argument, HMCL_STEAM_HMCL, the bridge folder and common Scoop installations in that order. |
| The Steam directory is missing | Set `$env:STEAM_DIR = 'D:\Steam'` to the folder containing userdata. |
| No tracking message | Close existing HMCL processes before pressing Play. A running launcher may receive the request outside the observed process tree. |
| Steam still shows Running | Set HMCL to exit after launching the game. If you cancelled before starting a game, close HMCL or press Ctrl+C in the bridge console. |
| The bridge has moved | Edit the Steam shortcut target and working directory, or remove the old entry and add it again. |

To inspect local versions, run `.\hmcl-steam.exe list 'D:\Games\.minecraft'`. This lists directories under `versions` containing a matching JSON file. It does not switch the active instance.

### Undo a change

Remove the non-Steam shortcut in Steam. To restore an entire previous shortcut list, exit Steam and save a copy of the current `shortcuts.vdf` first. An automatic edit to an existing file creates a `shortcuts.vdf.hmcl-steam-*.bak` beside it. Copy the desired backup over `shortcuts.vdf`. Restoring a backup also reverts other shortcuts edited since that backup.

## Implementation and testing

The bridge follows descendants of the HMCL process it started. It checks Java game arguments and falls back to a visible GLFW30 or LWJGL window belonging to the candidate PID. It tracks the PID and start time through game exit. A short-lived intermediate process can escape polling. Another GLFW application in the same process tree can match the fallback. The bridge never logs Java command lines or terminates the game.

Two implementations informed the design:

- [Mica's shortcut manager](https://github.com/Mica-Technologies/minecraft-launcher/blob/9b4a9bf7a0554dc3b4df67e57585641f6eacaaae/rust/crates/mmcl-steam/src/shortcuts.rs) checks ownership and preserves app IDs during updates. This bridge matches the quoted executable and launch command, then replaces only the option bytes.
- [Launchpad's game monitor](https://github.com/VolantisDev/Launchpad/blob/42014397e65deac3187039cb1889dc4f700b3bf2/Lib/LaunchpadLauncher/Game/GameBase.ahk) associates window classes with process IDs. Here the candidate must also be a Java descendant of this HMCL session.

Build on Windows with stable Rust and the MSVC build tools. Exit Steam before testing. Integration tests use a temporary Steam profile and simulated launcher and game executables.

```powershell
cargo test --all-targets
cargo build --release --locked
.\target\release\hmcl-steam.exe --help
```

To check a downloaded ZIP, compare `(Get-FileHash .\hmcl-steam-windows-x64.zip -Algorithm SHA256).Hash` with the published SHA256SUMS file.
