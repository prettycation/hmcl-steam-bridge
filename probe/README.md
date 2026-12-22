# Minecraft presence test for Windows x64

Run this only on the sender's PC. The observer uses the normal Steam desktop friends list. No second app, sign-in prompt, password, token, Node.js or Minecraft installation is needed.

1. Keep Steam running and exit other games. Use an account with access to CS2. Testing can show CS2 and affect its recorded playtime. Keep game details visible to your friend.
2. Extract both files together into a new writable folder. Add Minecraft.exe to Steam as a non-Steam game named exactly Minecraft. Use the test entry, leaving the regular HMCL entry alone. You can also temporarily point the old entry at this EXE after recording its original target, start directory and launch options. Restore them afterwards.
3. Start the entry from Steam. Before enabling the API, ask your friend for the game title. If it is not Minecraft, the baseline is invalid. Running the EXE directly is a control only.
4. Confirm the AppID 730 test. Ask your friend for the exact title and the word and five digits on the line beneath. Record both in the sender's window. Ignore other text around the code. If absent after 45 seconds, leave the code empty. Repeat after the status changes. Keep personal details out of screenshots.
5. Close the test. The report in the extracted folder contains only app and game identifiers, title categories, expected codes, match flags and API acceptance. No user IDs, credentials or raw observer input. Remove only the extra test shortcut.

BOTH_OBSERVED requires Minecraft at baseline and both updates with correct codes. TITLE_CHANGED means both codes matched but the title changed. CONTROL_ONLY lacks the initial title. Other results are inconclusive. The observer is a person, not an automated receiver.

This experiment uses the local Steam client via Valve's steam_api64.dll. It tests the mapping used by [Steam Code Status](https://github.com/tudou0133/VSCode_SteamCodeStatus) with a Steam shortcut. It cannot set the game's display name via SetRichPresence. It does not run CS2, change installed game files, or connect HMCL or a Java agent.
