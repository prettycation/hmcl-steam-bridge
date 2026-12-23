# Minecraft Presence Test

Download **Minecraft-Presence-Test-win64.zip** from the fixed test release. Extract the complete archive to a writable directory. Run **Start.cmd** on Windows with Node.js 20+ on PATH. Production dependencies and the Java agent are included. No npm command is needed.

## Live Minecraft presence

1. Close other games and old probes. Your Steam desktop client may remain signed in.
2. Run Start.cmd, accept the test and log in to Steam or reuse the saved session.
3. Copy the JVM argument printed by the probe into your Minecraft instance's additional Java / JVM arguments in HMCL. For example:

   `"-javaagent:D:\Games\Presence Test\minecraft-presence-agent.jar"`

   Use the actual absolute path. Add the argument to the **game's JVM options**, outside the program arguments and launcher JVM options. No Fabric mod is required.
4. Launch the instance from HMCL. Ask a friend to check the desktop friends list as you enter and leave a world, change game mode, change difficulty, and join a server. Stop the probe or close the game to clear the activity.

The agent samples actual client state on the Minecraft thread approximately once a second and publishes a small heartbeat in `%LOCALAPPDATA%\HMCL-Steam-Bridge\PresenceProbe\live`. The sender publishes only changed status (with periodic refresh) using the previously verified App method, Destiny 2 AppID 1085660 and Minecraft game_extra_info. No player name, server address, world name or Minecraft credentials are collected. It stops on stale heartbeat, multiple active agent sessions or conflicting Steam activity. Steam may delay display updates.

Expected states include Main Menu, Singleplayer, Multiplayer, Survival, Creative, Adventure, Spectator, difficulty, dimension and game version when available. Unavailable fields are omitted. The agent targets Java 17+ and includes Mojang client mappings for stable 1.20 and 1.21 releases, plus named, Fabric intermediary and Forge SRG member lookups. Real-game compatibility across versions and loaders is still experimental. Only the synthetic Java client fixture has been tested in CI.

## Sign in

Choose account/password or QR login and follow Steam Guard. Only approve requests you initiated. The independent session may display Destiny 2, affect its playtime or interrupt other sessions. A Destiny 2 license is required.

The refresh token is encrypted using Windows DPAPI for the current Windows user in `%LOCALAPPDATA%\HMCL-Steam-Bridge\PresenceProbe\session.dpapi`. Passwords and Guard codes are not stored. Processes running as the same Windows user can decrypt the token.

| Command | Purpose |
| --- | --- |
| `node probe.cjs` | Live Minecraft presence |
| `node probe.cjs login` | Sign in only |
| `node probe.cjs logout` | Delete the local login cache (does not revoke remote sessions) |
| `node probe.cjs test` | Previous manual GameMod/App experiment |
| `node probe.cjs --self-test` | Offline protocol check |

Share the generated `report-*.json` after the live test, along with what your friend actually observed. Ctrl+C requests cleanup. Remove the JVM argument when you no longer need the agent.
