# Minecraft presence probe 2

Only the sender runs this Windows x64 build. Your friend just watches the expanded desktop Steam friends list.

1. Exit the previous probe and other games. Keep Steam online. Extract both files to the same writable folder, replacing the previous test files. Use the existing non-Steam **Minecraft** test shortcut. Do not overwrite the regular HMCL bridge.
2. Launch through Steam. Before enabling presence, confirm your friend sees Minecraft. If not, fix the baseline first.
3. Pick a game already licensed on the sender account. The test can show that game to friends and record playtime. It does not install or run the game. Leave the separate publisher option checked for the first run.
4. For B and C, wait 15–45 seconds. Select the observed title and enter the word and five digits from the second line, or leave it blank if missing. Check the box if the line contains anything else. Keep the generated report.
5. Repeat with the same profile and the publisher option unchecked to isolate the effect of process separation. Close the probe after recording each run. No QR login, password, game modification or observer software is required.

## What this tests

The original shortcut process keeps its Steam context in split mode. A child process starts its own Steamworks session for the selected AppID and sends two status updates over time. Only the local test codes travel over the parent/child pipe. In single-process mode, the shortcut process initializes Steamworks itself. Steam may prioritize one game or discard the status. The probe cannot force the friend's displayed name.

The [Valve localization endpoint](https://api.steampowered.com/ICommunityService/GetAppRichPresenceLocalization/v1/?appid=1085660&language=schinese) returned these formats on 2026-12-22 (English fallback when needed).

| Profile | Display token | Format |
| --- | --- | --- |
| Destiny 2 (1085660) | #RichStatus | %status% |
| Garry's Mod (4000) | #Status_Generic | %generic% |
| Counter-Strike 2 (730) | #bcast_Score | Score followed by %score% |

The CS2 control no longer sets map or mode. It may still include a localized score prefix. A published token alone does not guarantee delivery.

BOTH_OBSERVED requires Minecraft at baseline and on both updates, both codes matched and no reported extra text. TITLE_CHANGED means both codes matched but the title changed. EXTRA_TEXT means the title and codes matched but extra text was observed. Other results are inconclusive. Reports depend on accurate manual input. No Java agent is included.
