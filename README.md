<p align="center">
  <img src="art/logo_wordmark.png" alt="NEONCLIPBOARD" width="560" />
</p>

<p align="center"><b>The last 5 things you copied (text, links, code, images and files), one click away.</b><br/>
Part of <b>NeonTools</b>. Windows and macOS (Apple Silicon).</p>

<p align="center"><img src="art/splash.png" alt="" width="860" /></p>

---

## Quick start

1. **Download** from [Releases](../../releases/latest):
   - **Windows:** run `NEONCLIPBOARD_<version>_x64-setup.exe`.
   - **macOS:** open `NEONCLIPBOARD_<version>_aarch64.dmg` and drag NEONCLIPBOARD to Applications.
2. NEONCLIPBOARD lives in the tray and **starts with Windows**, so it is always keeping your last 5 copies. You can turn starting with Windows off in its settings.
3. **Click the tray icon** (or press <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>V</kbd>). A neon panel slides in on the right with five boxes, newest at the top.
4. **Click a box** (or press <kbd>1</kbd>–<kbd>5</kbd>) to put that item back on the clipboard, then paste it wherever you like. Clicking only copies; NEONCLIPBOARD never types into other apps.

<p align="center"><img src="docs/img/neonclipboard-guide.png" alt="Quick guide: the five boxes, header buttons, row layout" width="980" /></p>
<p align="center"><sub>Shown with demo data.</sub></p>

### What it keeps
| Copied | Shown as |
|---|---|
| Text | **TEXT**, with a preview and character count. Links show as **LINK** and code as **CODE**. |
| Images (screenshots, copied pictures) | **IMAGE**, with a thumbnail and its size. Clicking copies the full image back. |
| Files and folders (copied in Explorer / Finder) | **FILE** or **N FILES**, with their names. Clicking copies the same files back, ready to paste. |

- Copying something that's already in the list moves it back to the top instead of adding a duplicate.
- Each box shows which app the copy came from (Windows) and how long ago.
- Hover a box and press **✕** to remove it. **Clear history** is in the settings and the tray menu.

### Where it sits
Press the **dock** button in the header to choose **right**, **left**, **top**, **bottom** or **free**:
- **Right / left:** a slim column.
- **Top / bottom:** the same five boxes in a row.
- **Free:** drag it by the header anywhere you like. Its position is remembered.

The panel hides as soon as you click somewhere else. Press the **pin** button to keep it open. It also opens in front of other windows.

## Works with the other Neon apps

The NeonTools apps can see each other's windows and arrange themselves so they never overlap. Nothing needs setting up.

- **NEONREMEMBER** and **NEONCAP** sit in the **bottom-right corner, right above the taskbar**, stacked on top of each other. Whichever you opened first sits at the bottom.
- **NEONCLIPBOARD** docks to its edge right beside that corner stack.
- **Big windows** (NEONTASKS, NEONWORKSPACE, NEONDISK) keep out of a *pinned* NEONCLIPBOARD's space. While the panel only pops up briefly, it simply floats on top.

<p align="center"><img src="docs/img/neon-docking.png" alt="Neon apps docked together" width="980" /></p>

## Privacy

Everything stays on your computer. Nothing is uploaded.
- The history is saved in your app-data folder (`%APPDATA%\NeonClipboard` on Windows, `~/Library/Application Support/NeonClipboard` on macOS) so it survives a restart. Turn **Keep history after restart** off and it is kept in memory only.
- Copies that apps mark as private are **never saved**. This covers password managers, and anything excluded from Windows' own clipboard history.

## Build from source

```powershell
npm install
npm run tauri dev     # run
npm run tauri build   # installer in src-tauri/target/release/bundle
```

Requires Rust (stable) and Node 18+. Built with Tauri 2.

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
