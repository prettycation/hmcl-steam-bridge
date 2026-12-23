# Minecraft Presence Test

Download **Minecraft-Presence-Test-win64.zip** from the fixed test release. Extract the entire archive to a writable directory on Windows and keep its location stable. Node.js 20+ must be available on PATH. All npm dependencies and both Java agents are bundled.

## Play from Steam

1. Close Minecraft, HMCL and old presence probes. Remove any manually added `-javaagent` argument from earlier tests.
2. If you have not already signed in to the probe, run **Start.cmd** to sign in with password or QR and Steam Guard. This independent session may display Destiny 2, affect its playtime or interrupt other sessions. A Destiny 2 license is required.
3. Exit Steam completely, then run the following in the extracted directory using PowerShell:

   ```powershell
   .\hmcl-steam.exe add --live --replace-bridge
   ```

   This explicitly retargets an existing Minecraft shortcut owned by hmcl-steam-bridge to the test package, preserving its Steam shortcut ID and metadata. It refuses unrelated shortcuts. To select a specific instance add `--id "Instance name"`. To override detection add `--hmcl "D:\Games\HMCL.exe"`. A backup is saved when the shortcut is changed.
4. Reopen Steam, click Play on Minecraft, and choose an instance if prompted. No manual game JVM arguments are needed. The Steam shortcut hands the request to the Windows Explorer desktop shell and exits before HMCL starts. The detached worker waits briefly for Steam to clear the local non-Steam activity, then launches HMCL independently. No persistent service or administrator permission is required. The bridge adds the presence agent to HMCL 3.17.3's transient game launch options and starts the sender in a hidden window when it recognizes the game process. Normal HMCL launches and saved instance settings are unaffected. Other HMCL versions with a different launch API may launch without presence. Since Steam no longer owns the game process, its local Play button may become available while Minecraft is running; close the game normally instead of using Steam Stop. Steam Overlay, Steam Input and game recording based on the shortcut may not work. A second shortcut launch is ignored while a detached worker is active.
5. Ask a friend to check your desktop friends list as you enter and leave worlds, change game mode and difficulty, and join a multiplayer server. The shortcut icon is downloaded from the Minecraft Microsoft catalog, converted to ICO and registered during add, preserving custom artwork. Share the generated `report-*.json` with the observed result. Closing Minecraft stops the sender.

If the report says `LOGIN_REQUIRED` or cached authentication failed, run Start.cmd again. The game may still launch when presence fails. `OTHER_SESSION_PLAYING` means Steam rejected concurrent play; the test does not force a takeover. A direct bridge launch successfully displayed detailed status in a manual control test. The Explorer handoff still requires confirmation in the real Steam friends list. If Explorer is unavailable, the shortcut reports an error rather than falling back to a conflicting Steam-owned game process. Run hmcl-steam.exe live directly as a fallback.

To revert the shortcut to an installed stable bridge, exit Steam and edit its target and start directory to the stable `hmcl-steam-gui.exe`, or restore the saved shortcuts.vdf backup if no other shortcuts have changed since. Reopen Steam. No changes are made to your Scoop installation.

## Other commands

| Command | Purpose |
| --- | --- |
| `node probe.cjs login` | Sign in only and encrypt the session |
| `node probe.cjs logout` | Delete the local cache without revoking remote sessions |
| `node probe.cjs live` | Previous manual agent test |
| `node probe.cjs test` | Previous manual GameMod/App trial |
| `node probe.cjs --self-test` | Offline protocol check |

The refresh token is protected by Windows DPAPI for the current Windows user. Passwords and Guard codes are never persisted. Only approve login requests you initiated. Never share credentials, tokens or QR codes.

The Java agent samples the Minecraft client approximately once a second. States include menu, singleplayer/multiplayer, game mode, difficulty, dimension and version when available. It omits unavailable information. The sender consumes only the recognized game's scoped heartbeat. The agent targets Java 17+ with stable 1.20/1.21 Mojang mappings and experimental named, Fabric intermediary and Forge SRG lookups. Older Java is ignored without loading the sampler. No mod is required. Real client/version compatibility remains experimental.

The diagnostic report includes the launch mode (explorer or direct), worker parent, whether Steam activity variables were inherited, whether HMCL accepted the hook, whether the game command contained the agent and the sampler stage. It contains no full command line or credentials. GAME_EXITED_WITHOUT_STATE means the sender did not receive usable game state.
