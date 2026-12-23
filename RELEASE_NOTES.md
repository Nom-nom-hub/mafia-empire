# Mafia Empire 1.0.0 — first Windows release

Mafia Empire is a single-player, mouse-driven mafia strategy game for Windows 10 and 11.
You run a criminal empire through a dark strategic map: crime, businesses, territory, crew, rivals, war and police.

## What you can do right now

- **City:** play a 12-district city map (Harbor Row, Lantern Quarter, Maple Heights, Cedar Grove, Old Town Row, Golden Mile, Ironworks, Civic Plaza, University Heights, Sky Harbor, Emerald Park and The Undercity) with district control, adjacency effects and a live city-control share.
- **Districts:** claim land, press rival districts, station named guard officers, and watch heat and district history.
- **Businesses:** buy, upgrade and staff legal fronts and illegal operations; collect daily income and pay upkeep and wages.
- **Crime and crew:** run jobs, train skills, hire helpers, take crew orders and manage your notoriety.
- **Rivals:** five rival crews claim districts, build businesses, raid, demand tribute and sign or refuse truces.
- **Wars and peace:** declare war, attack rival districts, defend your own, demand tribute and make peace.
- **Police:** gain heat through crimes and wars, face investigations and cases, bribe officers, lay low, survive raids and shutdowns, serve jail time, use a lawyer and buy your way out.
- **Milestones and the endgame:** earn ten ordered campaign milestones, hold 70% of the city for 10 days to become **Boss of the City**, then keep playing against a federal task force. The **City Sovereign** stretch goal is 90% for 20 days. A rival at 70% for 10 days, collapse, or 30 jail days in one run ends the run with a score, rank and legacy record.
- **Saves:** the game saves automatically in a local SQLite database, supports offline catch-up, keeps backups and migrates older saves forward.

## Install on Windows (unsigned build)

These installers are unsigned. No certificate is used.

1. Download `MafiaEmpire_1.0.0_x64-setup.exe` (recommended setup) or `MafiaEmpire_1.0.0_x64_en-US.msi`.
2. Run the file. Windows SmartScreen may show "Windows protected your PC".
3. Click **More info**, then **Run anyway**.
4. Follow the installer, then start **Mafia Empire** from the Start menu.

## Checksums

`SHA256SUMS.txt` lists the SHA-256 hash for each installer asset:

<!-- SHA256SUMS -->

To check a file in PowerShell:

```powershell
Get-FileHash -Algorithm SHA256 .\MafiaEmpire_1.0.0_x64-setup.exe
Get-FileHash -Algorithm SHA256 .\MafiaEmpire_1.0.0_x64_en-US.msi
```

Compare the output with `SHA256SUMS.txt`.

## Where saves live on Windows

The game stores its data in the Tauri app data folder:

- Saves: `%APPDATA%\com.mafiaempire.desktop\worlds\solo.db`
- Backups: `%APPDATA%\com.mafiaempire.desktop\backups\solo\`

The full path is usually `C:\Users\<You>\AppData\Roaming\com.mafiaempire.desktop\`.
You can paste `%APPDATA%\com.mafiaempire.desktop` into File Explorer to open it.

## Notes

- Single-player only in this release. Peer-to-peer networking is not enabled in the UI yet.
- No telemetry, no account and no paid services.
