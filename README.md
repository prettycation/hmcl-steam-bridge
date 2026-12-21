# HMCL Steam Bridge

Play Minecraft Java Edition from Steam on Windows x64. Keep managing versions, accounts and mods in [HMCL](https://github.com/HMCL-dev/HMCL). Press **Play** in Steam to choose an exported instance in a small Windows dialog, start a favorite immediately, or open HMCL as usual.

## Install

Use [Scoop](https://scoop.sh) and the [margin bucket](https://github.com/prettycation/margin). Skip the first command if you already have the bucket.

```powershell
scoop bucket add margin https://github.com/prettycation/margin
scoop install margin/prettycation.hmcl-steam-bridge
```

Alternatively, extract the [Windows x64 ZIP](https://github.com/prettycation/hmcl-steam-bridge/releases/latest/download/hmcl-steam-windows-x64.zip) to a permanent directory and add it to PATH. Open a new terminal.

## Choose a version from Steam

1. Run `hmcl-steam folder` to open the private instance directory. Copy its path.
2. In HMCL, select an instance and use **Generate launch script**. Save the Windows batch file in that directory. The file name becomes the menu label. For example, save `Fabric 1.21.bat` and `Vanilla.bat` to offer two choices.
3. Run `hmcl-steam menu` to preview the picker. Double-click an instance or select it and press **Play**. The bridge runs the exported script directly, skipping the HMCL main window.
4. Run `hmcl-steam detect`. Find your Steam account folder number under `userdata`. For example, use `12345678` for `userdata\\12345678\\config`.
5. **Exit Steam completely**, then run the command below with your own number. Restart Steam and launch **Minecraft**.

```powershell
hmcl-steam add 12345678 --menu
```

The bridge provides the picker. It requires Windows PowerShell 5.1 and Windows Forms. Cancel closes the dialog without starting a game.

> **Keep exported scripts private.** They can contain account tokens and run commands. Only use batch files you export yourself. Re-export after a login expires or when Java, loader, instance paths or launch arguments change. Direct launch does not refresh credentials or repair missing files.

## Start a favorite immediately

Use the exact name shown by `hmcl-steam list`, without the file extension. The first command tests a direct launch. The second sets the same instance as the Steam default while Steam is closed.

```powershell
hmcl-steam play "Fabric 1.21"
hmcl-steam add 12345678 --instance "Fabric 1.21"
```

Repeat `add` with another mode to update the same shortcut. The bridge preserves the Steam app ID and tags and backs up an existing shortcuts.vdf before editing it. If you already have a Minecraft shortcut pointing to another executable, update it manually or remove it before using `add`.

## Other launch options

To configure Steam manually, add `hmcl-steam.exe` as a non-Steam game and set its launch options using the table below.

| Steam launch options | Result |
| --- | --- |
| `menu` | Choose an exported instance |
| `play "Fabric 1.21"` | Run one exported instance |
| `launch "D:\\Games\\HMCL.exe"` | Open HMCL for sign-in and version selection |

Run `hmcl-steam add 12345678 "D:\\Games\\HMCL.exe"` to set the third mode automatically. Close any existing HMCL window first. This mode tracks the first game JVM in the launcher's process tree. Steam controls friend activity, playtime and overlay support.

## Implementation

Direct launch uses [HMCL's Windows script export](https://github.com/HMCL-dev/HMCL/blob/a2c98af57d21f90dd189b17fd5373f1908b5433b/HMCLCore/src/main/java/org/jackhuang/hmcl/launch/DefaultLauncher.java). The bridge waits for the script to finish. The picker lists only exported batch files in `%LOCALAPPDATA%\\hmcl-steam\\instances`. To inspect installed versions separately, use `hmcl-steam list "D:\\Games\\.minecraft"`.

[Mica's shortcut manager](https://github.com/Mica-Technologies/minecraft-launcher/blob/9b4a9bf7a0554dc3b4df67e57585641f6eacaaae/rust/crates/mmcl-steam/src/shortcuts.rs) informed ownership checks and in-place updates. [Launchpad's game monitor](https://github.com/VolantisDev/Launchpad/blob/42014397e65deac3187039cb1889dc4f700b3bf2/Lib/LaunchpadLauncher/Game/GameBase.ahk) informed the window-class fallback for Java descendants in HMCL mode.

Build with stable Rust and MSVC on Windows. Exit Steam before running `cargo test --all-targets`, then run `cargo build --release --locked`. Tests use a temporary Steam profile and simulated games.
