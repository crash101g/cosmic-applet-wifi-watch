# Wi-Fi Watch for Pop!_OS COSMIC

![Developed and tested on Pop!_OS 24.04 LTS](https://img.shields.io/badge/Pop!__OS-24.04_LTS-48B9C7?logo=popos&logoColor=white)
![COSMIC 1.11](https://img.shields.io/badge/COSMIC-1.11-574F4A)
![Rust](https://img.shields.io/badge/Rust-1.93%2B-CE422B?logo=rust&logoColor=white)

**Always know which network you're on. Get a red warning the moment it's the wrong one.**

Wi-Fi Watch is a small panel applet for the [COSMIC desktop](https://system76.com/cosmic), developed and tested on **Pop!_OS 24.04 LTS**. It shows your Wi-Fi network name and IP address in the top bar at all times. When you're on a network you didn't intend to use, it flashes red.

<p align="center">
  <img src="docs/panel-demo.svg" alt="Wi-Fi Watch in the COSMIC panel: plain text on a trusted network, blinking red on an untrusted one" width="760">
</p>

<sub>Illustration. Network names and addresses are examples.</sub>

---

## Why you'd want it

Your computer chooses Wi-Fi networks on its own. It joins whichever saved network has the strongest signal, reconnects after sleep, or falls back to a network you joined once months ago. The only clue is a Wi-Fi icon that looks the same on every network.

That matters when what you're doing depends on **which** network you're on.

Wi-Fi Watch adds three things:

- 👀 **Visibility.** The network name and IP are always in the corner of your screen. You don't have to click anything or open a terminal.
- 🚨 **A warning you won't miss.** A blinking red label appears within about a second of joining the wrong network.
- 🔀 **A one-click fix.** Click the label, then click the right saved network.

---

## What it looks like

Click the label in the panel to open Wi-Fi Watch. The popup shows your status first:

- **A status card**: green on a trusted network, red on the wrong one, with a ✓ or ✕ for each check (name, IP range, router).
- **One-click fixes** while the alert is on: **Switch to** the nearest trusted network, **Trust this network**, or **Quiet for 1 hour**. Quieting turns the label amber and stops the blinking until the hour is up or the network changes.
- **Your saved networks** with their signal strength and whether each one is trusted. Click a network to connect to it; the one you're on has a **Disconnect** button.

**On the wrong network.** The laptop has joined *CoffeeShop*, so the label blinks red and the card shows which checks failed. *HomeWiFi* is in range, so one click switches back:

<p align="center">
  <img src="docs/popup-alert.svg" alt="Wi-Fi Watch popup on an untrusted network: red status card with a cross for name, IP range and router, a Switch to HomeWiFi button, Trust this network and Quiet for 1 hour buttons, and the saved networks with signal strength, the mouse over HomeWiFi" width="560">
</p>

**Back where you should be.** This example uses watch mode, which alerts only on the networks you list. After switching, the label is plain again and the popup confirms the connection:

<p align="center">
  <img src="docs/popup-watch-mode.svg" alt="Wi-Fi Watch popup in watch mode on HomeWiFi: green status card saying it is not a watched network, the saved networks with HomeWiFi connected, and the message Connected to HomeWiFi" width="560">
</p>

### More situations

**On a watched network.** In watch mode, Wi-Fi Watch alerts only on the networks you list, such as a test lab. Here the laptop is on *LabNet*, whose name and IP range are both on the watch list:

<p align="center">
  <img src="docs/popup-watch-alert.svg" alt="Wi-Fi Watch popup in watch mode on the watched network LabNet: red status card with crosses for the watched name and IP range, Switch to HomeWiFi and Quiet for 1 hour buttons" width="560">
</p>

**Alert quieted.** After **Quiet for 1 hour**, the label and the card turn amber and the blinking stops. **Alert again now** turns it back on early. Joining another network ends the quiet hour too:

<p align="center">
  <img src="docs/popup-quiet.svg" alt="Wi-Fi Watch popup with the alert quieted: amber panel label and status card saying the alert is quieted until 15:42 or until the network changes, and an Alert again now button" width="560">
</p>

**Switching networks.** Click a saved network, or **Switch to**, and its row reads *Connecting…* until NetworkManager finishes. The other networks and buttons wait until then:

<p align="center">
  <img src="docs/popup-switching.svg" alt="Wi-Fi Watch popup while switching networks: HomeWiFi reads Connecting…, the other networks and buttons are greyed out until it finishes, and the message Connecting to HomeWiFi…" width="560">
</p>

### Settings

Press **Settings…** for the settings pages: Rules, Alert, Panel label, History and General. Changes save as you make them. Rules are lists of entries, with a **+** button that adds the network, range or router you're on now. **Try a network** shows whether a given name and address would alert. Here the router of *HomeWiFi* isn't trusted yet, so **+ This router** adds it:

<p align="center">
  <img src="docs/popup-settings.svg" alt="Wi-Fi Watch settings, Rules page: trusted-network mode selected, lists of trusted network names, IP ranges and routers with a + This router button, matching options, and the Try a network box" width="760">
</p>

### Customising what's shown

**The panel label.** Choose what the label shows: the network name, the IP address, the interface, or any mix with your own text. When you're not on Wi-Fi it shows `no_ssid_text` and `no_ip_text`. The alert can blink or stay solid red, and its colours can be changed in the config file:

<p align="center">
  <img src="docs/panel-styles.svg" alt="The Wi-Fi Watch panel label in each preset format (name and IP, name, IP, interface and IP), when not on Wi-Fi, and when alerting in red, in custom yellow and black, and quieted in amber" width="560">
</p>

**Settings → Panel label** has a box for the format, a live preview, and buttons for the common formats. Here the label shows the network name only:

<p align="center">
  <img src="docs/popup-settings-label.svg" alt="Wi-Fi Watch settings, Panel label page: the format {ssid} with its preview HomeWiFi, and the preset buttons Name + IP, Name, IP and Interface + IP" width="760">
</p>

<details>
<summary><b>Settings → Alert</b>: blinking or solid, and blink speed</summary>

<p align="center">
  <img src="docs/popup-settings-alert.svg" alt="Wi-Fi Watch settings, Alert page: Blink on, blink speed 500 milliseconds, and a note on Quiet for 1 hour" width="760">
</p>
</details>

<details>
<summary><b>Settings → General</b>: start at login, popup layout, config file and setup</summary>

<p align="center">
  <img src="docs/popup-settings-general.svg" alt="Wi-Fi Watch settings, General page: start at login, safety re-check every 60 seconds, the choice of popup layout, Open config file, Run setup again and Quit Wi-Fi Watch" width="760">
</p>
</details>

### First run

The first time you open it, Wi-Fi Watch asks one question about the network you're on:

<p align="center">
  <img src="docs/popup-setup.svg" alt="Wi-Fi Watch first-run screen on HomeWiFi: Trust it, alert everywhere else; Alert while I'm on it; or Just show the network name for now" width="560">
</p>

### Classic layout

The original layout keeps every setting and the network switcher in one wide popup, with Save and Revert buttons. To use it, go to **Settings… → General → Popup layout → Classic**, or set `ui = "classic"` in the config file. To come back, press **New layout** at the bottom of the classic popup.

<p align="center">
  <img src="docs/popup-classic.svg" alt="Wi-Fi Watch classic popup on an untrusted network: red panel label, alert status line, trusted-network settings, and the saved-network list with HomeWiFi selected and the Connect button enabled" width="820">
</p>

<sub>Illustrations of the real layouts. Network names and addresses are examples.</sub>

---

## Real-world examples

### 🏠 "My laptop keeps hopping between the networks at home"

You might have several networks at home: the main router, a mesh extender, a lab or IoT network, and a guest network. Your laptop moves between them depending on which room you're in and which signal is strongest. Some tasks only work on one of them:

- the NAS backup only reaches the server from the **main** network;
- flashing firmware onto a smart device needs the **IoT** network;
- the printer and the TV only appear on the network they're on;
- your work VPN breaks on the guest network.

Without Wi-Fi Watch, you find out when the task fails. With it, you **trust** only the network the task needs. You'll see right away when the laptop has wandered onto another one, and you can switch back from the same popup.

### 🧪 "I work on an isolated test network and must never forget it"

Security testing, hardware hacking, a malware lab, or a staging network with test DNS. You connect to `dangerzone` on `10.0.0.0/24` on purpose, and later you forget you're still on it. Then you're browsing, signing in to accounts or pushing code through a network you don't trust.

In **watch mode**, Wi-Fi Watch blinks red for as long as you're on that network or in that address range.

### ☕ Travel and public Wi-Fi

Switch to **trusted mode** and list your home and office networks. **Every other network** (cafés, hotels, airports, conferences) flashes red until you're back on one you trust. It's a constant reminder to turn on your VPN, or to leave sensitive work for later.

### 🎭 Fake networks with the same name

Anyone can set up a fake Wi-Fi network named `HomeWiFi`. Many home routers use `192.168.1.x` addresses, so an imposter can easily match your network's name **and** address range. That's why Wi-Fi Watch can also trust your router's **hardware ID** (its MAC address). A copy of the name and address range alone doesn't pass, so the imposter still flashes red.

### 🕵️ "Why did my 3 a.m. backup fail?"

Wi-Fi Watch can keep a **history log** of every network change: time, network, IP, router and access point. The next time something fails at an odd hour, you can check whether the computer had quietly switched to the guest network.

```
2026-11-27 02:58:10  TRUSTED    network=HomeWiFi  ip=192.168.1.42  router=02:00:5e:10:00:01  ap=02:00:5e:10:00:02
2026-11-27 03:01:44  UNTRUSTED  network=Guest     ip=192.168.50.17 router=02:00:5e:20:00:01  ap=02:00:5e:20:00:02
```

---

## Features

| | |
|---|---|
| **Always-on display** | Wi-Fi name and IP in the top panel. You choose the format: `{ssid}`, `{ip}`, `{iface}`. |
| **Two ways to alert** | **Trusted mode**: everything except your trusted networks blinks red. **Watch mode**: only networks you list blink red. |
| **Three ways to match a network** | Network name, IP range (`10.0.0.0/24` or `192.168.1.`), and router or access-point MAC address. You choose whether **all** or **any one** must match. |
| **Instant detection** | Listens for NetworkManager events and reacts in about 1 second. It doesn't check on a timer, so it uses no CPU while idle. |
| **Quick network switcher** | A list of your saved Wi-Fi networks, the connected and in-range ones first, with their signal strength. Click one to connect to it, or Disconnect from the one you're on. It shows 5 at a time and scrolls if you have more. |
| **One-click fixes** | On the wrong network: switch to a trusted network in range, trust the current one, or quiet the alert for an hour. |
| **Settings pages** | Change everything without editing files. Changes save at once, and **+** buttons fill in the network, IP range and router you're connected to now. A **Try a network** box tests your rules. |
| **First-run setup** | One question on first open sets up your first trusted or watched network. |
| **Classic layout** | Prefer everything in one popup? Switch back in Settings → General. |
| **History log** | Records every network change. Rotates automatically at 1 MB. |
| **Behaves like a normal applet** | Starts at login (optional) and has an Exit button. Reopen it from **Applications → Wi-Fi Watch**. |
| **Customisable alert** | Blinking or solid red, blink speed, alert colours. |

### Lightweight and private

- **Local only.** It asks NetworkManager and the kernel about your own connection, and never sends anything over the network. The one exception: right after you join a network, if the router's hardware address isn't known yet, it pings the router once to look it up.
- **No battery drain.** The event listener sleeps until the network changes. Measured on a laptop: about **34 ms of CPU per check**, **0 ms while idle**, and about **22 MB** of memory for the applet plus about **11 MB** for the listener.
- **No background scanning.** It reads results NetworkManager already has and never makes your Wi-Fi scan.

---

## Install

**Requirements:** COSMIC desktop and NetworkManager. Building from source also needs Rust **1.93 or newer**.

### Tested on

Wi-Fi Watch was developed and tested on:

| Component | Version |
|---|---|
| Operating system | **Pop!_OS 24.04 LTS** |
| Desktop | COSMIC 1.11 (`cosmic-session`, `cosmic-panel` 1.11.0) |
| NetworkManager | 1.46.0 |
| Linux kernel | 7.2 |
| Rust | 1.100 (needs 1.93 or newer) |

Other Linux distributions running COSMIC with NetworkManager should work, but haven't been tested.

### Prebuilt (no Rust needed)

Each [release](https://github.com/crash101g/cosmic-applet-wifi-watch/releases) has a prebuilt archive for 64-bit x86 PCs with glibc 2.39 or newer (Pop!_OS 24.04 LTS / Ubuntu 24.04 or later):

```bash
tar -xzf cosmic-applet-wifi-watch-*-x86_64-linux.tar.gz
cd cosmic-applet-wifi-watch-*-x86_64-linux
./install.sh
```

It does the same as the source install below, without the build step. Maintainers make the archive with `./packaging/make-release.sh`.

### From source

```bash
# 1. Rust (skip if you already have it; otherwise run `rustup update`)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# 2. Build tools
sudo apt install build-essential pkg-config cmake libxkbcommon-dev libwayland-dev

# 3. Build and install
git clone https://github.com/crash101g/cosmic-applet-wifi-watch.git
cd cosmic-applet-wifi-watch
./install.sh
```

The install script builds the applet, installs it for your user only (no `sudo`), and places it in the top panel next to the network icon. The first build takes a few minutes.

If the applet doesn't appear within a few seconds, run `pkill cosmic-panel`. The panel restarts on its own.

## Quick start

1. While connected to a network you trust, **click** the network label in the top panel.
2. On the setup screen, choose **Trust it, alert everywhere else**.

To trust another network, connect to it and press **Trust this network** in the popup. Everything else will flash red.

In the classic layout: choose **Flash red when… on any network except trusted ones**, press **+ Network**, **+ IP range** and **+ Router** on each network you trust, then press **Save**.

## Configuration

You can change everything in the settings window. The settings are also stored in a commented file, `~/.config/wifi-watch/config.toml`:

```toml
mode = "trusted"                       # "trusted" = alert on everything except the trusted lists
                                       # "watch"   = alert only on the danger lists
trusted_ssids   = ["HomeWiFi", "OfficeWiFi"]
trusted_subnets = ["192.168.1.0/24"]
trusted_hw      = ["02:00:5e:10:00:01"] # router or access-point MAC
trusted_require_both = true            # true = all filled-in lists must match; false = any one

danger_ssids   = ["dangerzone"]
danger_subnets = ["10.0.0.0/24"]

format       = "{ssid}  {ip}"            # placeholders: {ssid} {ip} {iface}
no_ssid_text = "no wifi"               # shown for {ssid} when not on Wi-Fi
no_ip_text   = "no ip"                 # shown for {ip} without an IPv4 address
blink        = true
blink_ms     = 500
alert_background = "#d01b1b"           # alert colours (hex)
alert_text       = "#ffffff"
poll_seconds = 60                      # safety re-check; changes are detected instantly
history      = true
start_at_login = true
ui             = "new"                 # "classic" = the original all-in-one popup
setup_done     = true                  # false = show the setup screen again
```

An empty list is ignored. For example, `trusted_ssids = []` means only the IP range and router are checked.

## Uninstall

```bash
./uninstall.sh                 # remove everything, including settings and history
./uninstall.sh --keep-config   # keep settings and history
./uninstall.sh --dry-run       # show what would be removed
```

The script removes the applet from the panel, the program, its menu and login entries, and (unless you use `--keep-config`) your settings and history. The source folder stays; delete it yourself if you no longer need it.

## How it works

- **Network name and access point:** `nmcli device wifi list --rescan no`
- **IP addresses:** `ip -4 addr`
- **Router hardware ID:** default route, then `ip neigh`
- **Instant detection:** a long-running `nmcli monitor`. Each change triggers one check right away and another once the network has settled.
- **User interface:** built in Rust with [libcosmic](https://github.com/pop-os/libcosmic), System76's toolkit for COSMIC applets.

## Limitations

- It checks **IPv4** addresses only; IPv6 addresses are ignored.
- It only reads networks managed by **NetworkManager**. Addresses added by other tools, such as `wg-quick`, are picked up at the next safety re-check (every 60 seconds by default).
- It needs the COSMIC desktop. It doesn't work on GNOME or KDE.
