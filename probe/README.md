# Minecraft presence test 3.1 — GameMod

This is an experimental Windows x64 sender, separate from the HMCL bridge. Only the sender runs it. It works against the installed Steam client and does not require a Steam login in the probe.

1. Close the previous probe and any running games. Keep Steam running and signed in. Use an account with a Destiny 2 license. Testing may show Destiny 2 or record its playtime. Your friend must be able to see your game activity in the expanded desktop friends list.
2. Extract the new archive into a fresh writable folder. Launch Minecraft.exe directly, outside Steam. Do not use the non-Steam shortcut from tests 1 and 2. Confirm the test only if you accept the above.
3. In A, ask for the actual game title before sending a status. In B and C, wait 15–45 seconds for each update. Record the actual title and the word and five digits read by your friend. Leave missing codes blank. Check the box for any extra status text.
4. Retain report-v3.1-*.json. It records app and game identifiers (as strings for 64-bit IDs), setup stage, API acceptance and manual observations. Close the window to end the test. No credentials, account identifiers or raw friend text are recorded.

## Diagnostics in 3.1

Where available, the Windows x64 runtime function record bounds method reads to the function, up to 4096 bytes. The offline regression test checks a name reference at byte 300 and an earlier return. The report includes the DLL version, number of methods examined in the last interface, lookup stop reason, limited or skipped method count and total names resolved beyond the old byte limit. A missing name does not prove the method was removed. A spawn reply of not_called means the launch stage was never reached.

## What changed

The publisher requests a type 1 GameMod ID (base 1085660, mod tag MCST with bit 31 set) and title Minecraft. Steam is asked to start the same executable in marker mode. The marker reports its SteamGameId and SteamAppId over a per-run local pipe and exits when the publisher closes. It does not launch any game. The publisher sets status and steam_display = #RichStatus through the local client friends interface. The probe does not start Destiny 2 or alter game files.

This build depends on undocumented, version-sensitive client interfaces. It can fail or the isolated publisher can crash after a Steam update. No fallback to a normal App session or another AppID is attempted. On failure send the stage and report. missing_SpawnProcess means the required method could not be identified in that client. marker_timeout means no marker acknowledgement. license means the eligibility check failed.

A matching marker ID is evidence about the local process only. BOTH_OBSERVED requires all three Minecraft titles, both distinct codes and no extra words. BOTH_AFTER_UPDATE means the baseline differed. TITLE_CHANGED means both codes matched but one of the titles changed. A successful local return value alone never establishes visibility.

## References

- [AlterWare iw6-mod](https://git.alterware.dev/alterware/iw6-mod/src/commit/f367832622fb4c62f4154e330c8ead1554bcf156/src/client/component/steam_proxy.cpp) for GameMod identity and named launch.
- [BOIII](https://github.com/Ezz-lol/boiii-free/blob/main/src/client/component/steam_proxy.cpp) for local Steam client interfaces and app-scoped presence. Its regular App launch is not used.
- [Valve localization data](https://api.steampowered.com/ICommunityService/GetAppRichPresenceLocalization/v1/?appid=1085660&language=schinese) for the pure text token.
- [Iced](https://github.com/icedland/iced) for resolving the known methods in the publisher's own loaded Steam library. License included.

CI tests the ID format, the window, publisher and marker communication, and report decisions offline. It cannot verify the installed Steam build or the friend's display.
