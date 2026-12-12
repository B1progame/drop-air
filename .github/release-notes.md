## Drop Air 2.0.16

**Linux window**
- The app window now opens on Wayland (KDE Plasma, Bazzite, GNOME) instead of falling back to a browser.
- Drop Air draws its own title bar: move, resize, maximize, minimize and close. `--native-frame` keeps your desktop's title bar.
- The graphics card is used again; software drawing is only the fallback for NVIDIA and machines without a render device (`DROP_AIR_SOFTWARE_RENDERING=1` forces it).

**Updates**
- Every kind of install gets its own file and updates its own way; checksums are required and a failed install never closes the app.
- Flatpak updates through a signed repository: your software store, `flatpak update`, or the button in Drop Air.
- Download progress, release notes, cancel, retry and restart in Settings.

**Flatpak: moving from 2.0.15 or older** (the old version cannot update itself). Your settings stay:

    flatpak uninstall --user io.github.B1progame.DropAir
    flatpak install --user https://b1progame.github.io/drop-air/dropair.flatpakref

Do not add `--delete-data`. For a system-wide install use `--system` in both commands.
