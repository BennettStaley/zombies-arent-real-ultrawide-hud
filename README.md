# Centered HUD for Zombies Aren't Real

This Windows mod moves the gameplay HUD and loadout controls inward. The map, camera, and cursor keep using the full game window. The game still controls UI scale and font size.

![Planning view with the deployment and loadout controls centered on a 32:9 display](screenshots/planning-32x9.png)

At 5120x1440, the toolbar uses the middle 3360 pixels. This screenshot predates v0.2.0, which also moves the new-unit notification inward.

| Game window | Centered UI width | Example |
| --- | --- | --- |
| Below 2:1 | Full width | 2560x1440 stays at 2560 |
| 2:1 up to 3:1 | 16:9 | 3440x1440 uses 2560 pixels |
| 3:1 and wider | 21:9 | 5120x1440 uses 3360 pixels |

The mod uses the current game window, including when you resize it. It adjusts the planning and battle bars, tutorial and new-unit notifications, the upper-left readout, level label, Stats panel, selection panels, and loadout grid. The main menu, settings, map editor, and map markers keep their original layouts.

## Use

1. Close the game. If upgrading, run the old installer's restore command first.
2. In your Steam Library, right-click the game and choose Properties > Installed Files > Browse. Create a folder named `CenteredHUD` beside `zombies-arent-real.exe`.
3. Download `centered-hud.exe` from [Releases](https://github.com/BennettStaley/zombies-arent-real-ultrawide-hud/releases/latest) into that folder.
4. Open PowerShell in the game folder and run the install command.

```powershell
.\CenteredHUD\centered-hud.exe install
```

Launch normally through Steam after installation. No Workshop activation is needed.

![Steam's Installed Files page with Browse and Verify integrity of game files](screenshots/steam-installed-files.jpg)

Check or remove the mod with the game closed.

```powershell
.\CenteredHUD\centered-hud.exe status
.\CenteredHUD\centered-hud.exe restore
```

The installer supports Windows build `73027f27` only. It saves the signed executable as `CenteredHUD\original-17b9c52a.exe.bak` and installs a locally modified, unsigned executable. Keep that backup. Restore the original before deleting the mod folder.

Steam updates or file verification can replace the patched executable. The installer checks the original and patched files byte for byte and refuses to replace an unfamiliar build. Never put an old backup over a newer game version.

## Build

Clone this repository into the game folder as `CenteredHUD`. Run these commands from the game folder with Rust installed.

```powershell
cargo build --release --locked --manifest-path .\CenteredHUD\Cargo.toml
Copy-Item .\CenteredHUD\target\release\centered-hud.exe .\CenteredHUD\centered-hud.exe
```
