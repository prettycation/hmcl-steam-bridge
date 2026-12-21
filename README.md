# HMCL Steam Bridge

Launch Minecraft Java Edition from Steam on Windows x64. Pick an instance from **HMCL's current game directory** each time, or save a favorite for one-click launch. HMCL manages your account, Java runtime, mods and game files. Live mode requires no exported scripts.

## Install

With [Scoop](https://scoop.sh) and the [margin bucket](https://github.com/prettycation/margin):

```powershell
scoop bucket add margin https://github.com/prettycation/margin
scoop install margin/prettycation.hmcl-steam-bridge
```

Skip the first command if you already have the bucket. To upgrade, run `scoop update prettycation.hmcl-steam-bridge`. Alternatively, extract the [Windows x64 ZIP](https://github.com/prettycation/hmcl-steam-bridge/releases/latest/download/hmcl-steam-windows-x64.zip) to a permanent folder and add that folder to PATH. Keep **hmcl-steam-agent.jar**, **hmcl-steam-gui.exe** and **hmcl-steam.exe** together.

Live mode targets [HMCL 3.17.3 for Windows](https://github.com/HMCL-dev/HMCL/releases/tag/v3.17.3) with Java 17 or newer. The adapter calls internal APIs which may change between HMCL releases.

## Set up Steam

1. Open HMCL, select your game directory and account, and launch an instance once. Choose the launcher visibility setting that closes HMCL after game launch if you want Steam to stop tracking the launcher. Exit HMCL before using the bridge.
2. Run the commands below. The first shows your HMCL path and Steam account folders. The second opens HMCL briefly, reads the visible instance IDs and closes it. The third lets you try the picker.

```powershell
hmcl-steam detect
hmcl-steam live-list
hmcl-steam live
```

3. Exit Steam completely. Run **one** command, then restart Steam and press **Play** on **Minecraft**.

| What happens when you press Play | Command |
| --- | --- |
| Choose a version in a dialog | `hmcl-steam add --live` |
| Start one instance immediately | `hmcl-steam add --live --id "Fabric 1.21"` |

With one Steam account, the bridge adds the shortcut automatically. With several accounts, the dialog shows Steam nicknames alongside account numbers and preselects the most recently used account. It reads `config/loginusers.vdf` locally. If names are unavailable, you can still choose by account number. Cancel leaves all shortcuts unchanged. To skip the dialog, use the account folder number shown by `hmcl-steam detect`, for example `hmcl-steam add 12345678 --live`.

Use the exact ID printed by `live-list`. To test a favorite without Steam, run `hmcl-steam live --id "Fabric 1.21"`. The picker runs in HMCL's JVM. The launcher may appear briefly before minimizing. Restore it from the taskbar if a prompt needs attention.

The bridge detects common Scoop paths including `HMCL-dev.HMCL`. To specify the Windows launcher explicitly, append `--hmcl "D:\\Games\\HMCL.exe"` to a live command. By default Steam saves only `live` and an optional `--id`. The bridge looks up HMCL on every launch. Only an explicit `--hmcl` pins the launcher path. The active directory and account come from that copy of HMCL each time.

## Steam artwork and launch behavior

Exit Steam and run `hmcl-steam add --live` again after upgrading from v0.5 or earlier. Repeat your `--id` or `--hmcl` options to keep a pinned instance or launcher. Steam starts the GUI entry without a console. The CLI remains available for diagnostics.

The add command downloads missing portrait, landscape and hero images from the Microsoft Store catalog for Minecraft Java & Bedrock Edition for PC. Existing artwork is preserved. Run the same command again to retry a download, or set `HMCL_STEAM_NO_ART=1` to skip artwork requests.

Steam friends see the standard non-Steam game activity. Custom Steam Rich Presence requires Steamworks integration and published localization tokens.

## Upgrading from the script picker

Close Steam and run `hmcl-steam add --live` once. With the same bridge executable path, this updates the existing launch options while keeping the shortcut ID and tags. A backup is saved before changing an existing shortcuts.vdf. For a manually managed shortcut, set the target to `hmcl-steam-gui.exe` and the launch options to `live` or `live --id "Fabric 1.21"`.

Older `menu` and `play` shortcuts still run exported batch files. Live mode never reads these files. They can contain tokens, so keep them private and remove obsolete copies once you have switched.

## How it works

- Inspired by [HMCL-MCP](https://github.com/vfyjxf/HMCL-MCP), a per-launch Java agent uses HMCL's [JVM options](https://github.com/HMCL-dev/HMCL/blob/v3.17.3/docs/Contributing.md). It reads the selected repository on the JavaFX thread and calls [Instances.launch](https://github.com/HMCL-dev/HMCL/blob/v3.17.3/HMCL/src/main/java/org/jackhuang/hmcl/ui/instances/Instances.java). No MCP server or Node.js installation is required.
- HMCL handles sign-in and refresh through [LauncherHelper](https://github.com/HMCL-dev/HMCL/blob/v3.17.3/HMCL/src/main/java/org/jackhuang/hmcl/game/LauncherHelper.java). If authorization expires or is revoked, sign in again in HMCL. No script regeneration is needed.
- [Mica](https://github.com/Mica-Technologies/minecraft-launcher/blob/9b4a9bf7a0554dc3b4df67e57585641f6eacaaae/rust/crates/mmcl-steam/src/shortcuts.rs) informed shortcut ownership checks. [Launchpad](https://github.com/VolantisDev/Launchpad/blob/42014397e65deac3187039cb1889dc4f700b3bf2/Lib/LaunchpadLauncher/Game/GameBase.ahk) informed window detection. The bridge tracks the first matching Java descendant. Steam controls activity, playtime and overlay behavior.

## Build

On Windows with a JDK 17+ and Rust MSVC, exit Steam and run:

```powershell
javac --release 17 -d classes agent/Bridge.java
jar cfm hmcl-steam-agent.jar agent/MANIFEST.MF -C classes .
cargo test --all-targets
cargo build --release --locked
Copy-Item hmcl-steam-agent.jar target/release/
```
