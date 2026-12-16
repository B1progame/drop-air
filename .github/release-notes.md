## Drop Air 2.0.17

**Ethernet / Wi-Fi switch**
- A button in the header next to the theme button switches between Automatic, Ethernet only and Wi-Fi only.
- Sharing, the QR code and the search for other Drop Air PCs use only the chosen connection. Sending to another PC picks the fastest reachable address on it, so two PCs joined by a cable send over the cable.
- Large socket buffers let a single wired connection fill a fast link.

Flatpak users update from Settings, `flatpak update` or their software store. If you installed 2.0.15 or older from a downloaded file:

    flatpak uninstall --user io.github.B1progame.DropAir
    flatpak install --user https://b1progame.github.io/drop-air/dropair.flatpakref
