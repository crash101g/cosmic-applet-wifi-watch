Wi-Fi Watch @VERSION@ - prebuilt for 64-bit x86 Linux

Needs: the COSMIC desktop, NetworkManager, and glibc 2.39 or newer
(Pop!_OS 24.04 LTS / Ubuntu 24.04 or later). Built and tested on Pop!_OS 24.04 LTS.

Install (for your user only, no sudo):
    ./install.sh

This copies the applet to ~/.local/bin and adds it to the top panel next to the
network icon. If it doesn't appear within a few seconds, run: pkill cosmic-panel

Uninstall:
    ./uninstall.sh                 remove everything, including settings and history
    ./uninstall.sh --keep-config   keep settings and history

Source, documentation and building from source:
    https://github.com/crash101g/cosmic-applet-wifi-watch
