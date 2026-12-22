# Minecraft presence experiment

Download **Minecraft-Presence-Test-win64.zip** from the test release. Extract it to a writable directory on Windows and run **Start.cmd**. Node.js 20+ must be on PATH. The archive includes the production dependencies. No npm command or package download is needed. Steam login requires internet access.

## Sign in

Use your own PC. Choose 1 for an account name and a hidden password or 2 for a Steam Mobile QR code. Follow the Steam Guard prompt. Only approve a request you initiated. Never share a QR code, password, Guard code, token or terminal screenshot.

The probe opens an independent Steam session. The desktop client can stay signed in. Windows DPAPI protects the refresh token for the current Windows user in `%LOCALAPPDATA%\HMCL-Steam-Bridge\PresenceProbe\session.dpapi`. Passwords and Guard codes are never saved. Programs running as the same Windows user can decrypt the token. Press Enter to reuse it or 1 to sign in again if it expires. A successful new login replaces the previous cache.

- `node probe.cjs login` tests sign-in without publishing activity.
- `node probe.cjs logout` deletes the local cache. Close the probe first. This does not revoke Steam sessions remotely.
- `node probe.cjs --self-test` checks simulated activity and observations offline.

## Test with a friend

Close games and older probes. This test needs a Destiny 2 license and may show Destiny 2, affect playtime or interrupt another session. It does not launch HMCL or either game. It stops if Steam reports another playing session. Type YES to proceed.

Ask a friend to read the game title and status from the expanded desktop friends list. They need no software. Keep the expected numbers private. For MENU and SURVIVAL, enter the observed title code and five digits, adding + for extra text. The GameMod trial runs first. An ordinary App trial follows if needed. Leave the probe open until completion. Ctrl+C requests cleanup. The test times out after ten minutes. Check that activity ended before resuming play.

Share only the generated report-*.json. BOTH_OBSERVED means both numbers matched with the Minecraft title and no extra text according to your manual observations. This does not confirm HMCL integration.
