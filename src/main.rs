//! COSMIC panel applet: shows Wi-Fi SSID + IPv4 address, blinks red on "danger" networks.
//! Config: ~/.config/wifi-watch/config.toml (re-read on every poll, so edits apply live).

use cosmic::app::{Core, Task};
use cosmic::iced::widget::container as iced_container;
use cosmic::iced::window::Id;
use cosmic::iced::{time, Background, Border, Color, Length, Rectangle, Subscription};
use cosmic::surface::action::{app_popup, destroy_popup};
use cosmic::iced::core::layout::Limits;
use cosmic::widget::{button, column, container, divider, radio, row, scrollable, settings, text, text_input, toggler};
use cosmic::Element;
use serde::{Deserialize, Serialize};
use std::net::Ipv4Addr;
use std::path::PathBuf;
use std::time::Duration;

const APP_ID: &str = "dev.local.CosmicAppletWifiWatch";

const DEFAULT_CONFIG: &str = r##"# Wi-Fi Watch applet configuration. Changes apply within a few seconds.

# Wi-Fi network names (SSIDs) that trigger the red blinking alert.
danger_ssids = ["dangerzone"]

# IPv4 ranges that trigger the alert. Use CIDR ("10.0.0.0/24") or a plain
# prefix string ("192.168.50."). Any IPv4 on any interface is checked.
danger_subnets = ["10.0.0.0/24"]

# Match SSIDs ignoring upper/lower case.
ssid_ignore_case = true

# What to show. Placeholders: {ssid} {ip} {iface}
format = "{ssid}  {ip}"

# Text shown when not connected to Wi-Fi / no IPv4 address.
no_ssid_text = "no wifi"
no_ip_text = "no ip"

# Network changes are detected instantly. poll_seconds is a safety-net re-check
# (also how fast edits to this file are picked up). blink_ms = blink speed.
poll_seconds = 60
blink_ms = 500

# Set to false for a solid red alert instead of blinking.
blink = true

# Alert colors (hex).
alert_background = "#d01b1b"
alert_text = "#ffffff"

# Put the applet back in the panel automatically when you log in.
start_at_login = true

# mode = "watch":   alert only on the danger_ssids / danger_subnets above.
# mode = "trusted": alert on EVERYTHING except the trusted networks below.
mode = "watch"
trusted_ssids = []
trusted_subnets = []
# Trusted mode: true = network name AND IP must both be trusted; false = either one.
# (An empty list is ignored, e.g. trusted_ssids = [] means only the IP is checked.)
trusted_require_both = true
# Trusted router / access-point hardware IDs (MAC addresses). A fake network can copy
# a name and IP range, but not easily your router's MAC. Matches either the router
# (default gateway) MAC or the Wi-Fi access point's BSSID.
trusted_hw = []

# Log every network change to ~/.local/state/wifi-watch/history.log
history = true
history_max_kb = 1024

# Popup layout: "new" = status first, settings on their own pages;
# "classic" = the original single window with every setting on it.
ui = "new"

# Show the one-question setup screen the next time the popup opens.
setup_done = false

# Classic popup width, and the most height any popup may take
# (logical pixels, i.e. after display scaling). Taller content scrolls.
popup_width = 780
popup_max_height = 640
"##;

#[derive(Deserialize, Serialize, Clone, Debug)]
#[serde(default)]
struct Config {
    danger_ssids: Vec<String>,
    danger_subnets: Vec<String>,
    ssid_ignore_case: bool,
    format: String,
    no_ssid_text: String,
    no_ip_text: String,
    poll_seconds: u64,
    blink_ms: u64,
    blink: bool,
    alert_background: String,
    alert_text: String,
    start_at_login: bool,
    /// "watch": alert on the danger lists. "trusted": alert on everything except the trusted lists.
    mode: String,
    trusted_ssids: Vec<String>,
    trusted_subnets: Vec<String>,
    /// Trusted mode: true = name AND IP must both be trusted; false = either is enough.
    trusted_require_both: bool,
    /// Trusted router (default gateway) or access-point (BSSID) MAC addresses.
    trusted_hw: Vec<String>,
    /// Append network changes to ~/.local/state/wifi-watch/history.log
    history: bool,
    /// Rotate the history log (to history.log.1) when it exceeds this size.
    history_max_kb: u64,
    /// Settings popup size in logical pixels (after display scaling). Taller content scrolls.
    popup_width: u32,
    popup_max_height: u32,
    /// "new" (status first + settings pages) or "classic" (the original all-in-one popup).
    ui: String,
    /// false = show the first-run setup screen. Missing from older configs, so they default to true.
    setup_done: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            danger_ssids: vec!["dangerzone".into()],
            danger_subnets: vec!["10.0.0.0/24".into()],
            ssid_ignore_case: true,
            format: "{ssid}  {ip}".into(),
            no_ssid_text: "no wifi".into(),
            no_ip_text: "no ip".into(),
            poll_seconds: 60,
            blink_ms: 500,
            blink: true,
            alert_background: "#d01b1b".into(),
            alert_text: "#ffffff".into(),
            start_at_login: true,
            mode: "watch".into(),
            trusted_ssids: vec![],
            trusted_subnets: vec![],
            trusted_require_both: true,
            trusted_hw: vec![],
            history: true,
            history_max_kb: 1024,
            popup_width: 780,
            popup_max_height: 640,
            ui: "new".into(),
            setup_done: true,
        }
    }
}

fn config_path() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"));
    base.join("wifi-watch").join("config.toml")
}

fn load_config() -> Config {
    let path = config_path();
    match std::fs::read_to_string(&path) {
        Ok(s) => toml::from_str(&s).unwrap_or_else(|e| {
            eprintln!("wifi-watch: bad config {}: {e}", path.display());
            Config::default()
        }),
        Err(_) => {
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(&path, DEFAULT_CONFIG);
            toml::from_str(DEFAULT_CONFIG).unwrap_or_default()
        }
    }
}

#[derive(Clone, Debug, Default)]
struct NetState {
    ssid: Option<String>,
    /// (interface, address) for every global IPv4 address.
    addrs: Vec<(String, Ipv4Addr)>,
    wifi_ifaces: Vec<String>,
    /// MAC of the Wi-Fi access point we're associated with.
    bssid: Option<String>,
    gw_ip: Option<Ipv4Addr>,
    /// MAC of the default gateway (router), from the neighbour table.
    gw_mac: Option<String>,
}

/// "AA-bb:CC:dd:ee:FF" -> "aa:bb:cc:dd:ee:ff"; None if not a MAC address.
fn normalize_mac(s: &str) -> Option<String> {
    let parts: Vec<&str> = s.trim().split([':', '-']).collect();
    (parts.len() == 6 && parts.iter().all(|p| p.len() == 2 && p.chars().all(|c| c.is_ascii_hexdigit())))
        .then(|| parts.join(":").to_lowercase())
}

async fn run(cmd: &str, args: &[&str]) -> String {
    match tokio::process::Command::new(cmd).args(args).output().await {
        Ok(o) => String::from_utf8_lossy(&o.stdout).into_owned(),
        Err(_) => String::new(),
    }
}

/// Split an nmcli terse line on unescaped ':' and unescape "\:".
fn nm_fields(line: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                if let Some(n) = chars.next() {
                    out.last_mut().unwrap().push(n);
                }
            }
            ':' => out.push(String::new()),
            _ => out.last_mut().unwrap().push(c),
        }
    }
    out
}

async fn probe() -> NetState {
    let (wifi, devs, ips) = tokio::join!(
        run("nmcli", &["-t", "-f", "ACTIVE,SSID,BSSID", "device", "wifi", "list", "--rescan", "no"]),
        run("nmcli", &["-t", "-f", "DEVICE,TYPE", "device"]),
        run("ip", &["-4", "-o", "addr", "show", "scope", "global"]),
    );

    let active = wifi.lines().map(nm_fields).find(|f| f.first().map(String::as_str) == Some("yes"));
    let ssid = active.as_ref().and_then(|f| f.get(1).cloned()).filter(|s| !s.is_empty());
    let bssid = active.as_ref().and_then(|f| f.get(2)).and_then(|b| normalize_mac(b));

    let wifi_ifaces: Vec<String> = devs
        .lines()
        .map(nm_fields)
        .filter(|f| f.get(1).map(String::as_str) == Some("wifi"))
        .filter_map(|f| f.into_iter().next())
        .collect();

    // "3: wlan0    inet 192.168.1.5/24 brd ..."
    let addrs = ips
        .lines()
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            let iface = it.nth(1)?.to_string();
            let _inet = it.next()?;
            let ip = it.next()?.split('/').next()?.parse().ok()?;
            Some((iface, ip))
        })
        .collect();

    // Router: default route (Wi-Fi first), then its MAC from the neighbour table.
    let routes = run("ip", &["-4", "route", "show", "default"]).await;
    let parsed: Vec<(Ipv4Addr, String)> = routes
        .lines()
        .filter_map(|l| {
            let w: Vec<&str> = l.split_whitespace().collect();
            let via = w.iter().position(|x| *x == "via")?;
            let dev = w.iter().position(|x| *x == "dev")?;
            Some((w.get(via + 1)?.parse().ok()?, w.get(dev + 1)?.to_string()))
        })
        .collect();
    let gw = parsed.iter().find(|(_, d)| wifi_ifaces.contains(d)).or(parsed.first()).cloned();
    let mut gw_mac = None;
    if let Some((ip, dev)) = &gw {
        let ip_s = ip.to_string();
        for attempt in 0..2 {
            let neigh = run("ip", &["neigh", "show", &ip_s, "dev", dev]).await;
            gw_mac = neigh
                .split_whitespace()
                .skip_while(|w| *w != "lladdr")
                .nth(1)
                .and_then(normalize_mac);
            if gw_mac.is_some() || attempt == 1 {
                break;
            }
            // Not in the table yet (e.g. just connected): one ping to the router fills it in.
            let _ = run("ping", &["-c", "1", "-W", "1", "-I", dev, &ip_s]).await;
        }
    }

    NetState { ssid, addrs, wifi_ifaces, bssid, gw_ip: gw.map(|g| g.0), gw_mac }
}

fn history_path() -> PathBuf {
    std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".local/state"))
        .join("wifi-watch/history.log")
}

fn append_history(line: &str, max_kb: u64) {
    use std::io::Write;
    let path = history_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if std::fs::metadata(&path).map(|m| m.len() > max_kb.max(16) * 1024).unwrap_or(false) {
        let _ = std::fs::rename(&path, path.with_extension("log.1"));
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "{line}");
    }
}

/// Open a text file in an editor (xdg-open doesn't know .toml/.log are text).
fn open_in_editor(path: &std::path::Path) {
    let opened = ["cosmic-edit", "gnome-text-editor", "gedit", "kate", "mousepad"]
        .iter()
        .any(|ed| std::process::Command::new(ed).arg(path).spawn().is_ok());
    if !opened {
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }
}

/// A saved NetworkManager Wi-Fi connection profile.
#[derive(Clone, Debug)]
struct SavedNet {
    name: String,
    uuid: String,
    ssid: String,
    active: bool,
    in_range: bool,
    /// Signal strength 0-100 from the last scan, if in range.
    signal: Option<u8>,
}

impl SavedNet {
    fn label(&self) -> String {
        let shown = if self.ssid.is_empty() || self.ssid == self.name {
            self.name.clone()
        } else {
            format!("{} ({})", self.name, self.ssid)
        };
        if self.active {
            format!("{shown} — connected")
        } else if self.in_range {
            format!("{shown} — in range")
        } else {
            shown
        }
    }
}

async fn load_saved_networks() -> Vec<SavedNet> {
    let (conns, visible) = tokio::join!(
        run("nmcli", &["-t", "-f", "NAME,UUID,TYPE,ACTIVE", "connection", "show"]),
        run("nmcli", &["-t", "-f", "SSID,SIGNAL", "device", "wifi", "list", "--rescan", "no"]),
    );
    // (ssid, signal) for every access point in the last scan
    let visible: Vec<(String, u8)> = visible
        .lines()
        .map(nm_fields)
        .filter_map(|f| Some((f.first()?.clone(), f.get(1)?.parse().ok()?)))
        .collect();
    let mut nets = Vec::new();
    for f in conns.lines().map(nm_fields) {
        if f.len() < 4 || f[2] != "802-11-wireless" {
            continue;
        }
        let ssid_out = run("nmcli", &["-g", "802-11-wireless.ssid", "connection", "show", "uuid", &f[1]]).await;
        let ssid = nm_fields(ssid_out.trim_end_matches('\n')).remove(0);
        let signal = visible.iter().filter(|(v, _)| *v == ssid).map(|(_, s)| *s).max();
        nets.push(SavedNet {
            in_range: signal.is_some(),
            signal,
            name: f[0].clone(),
            uuid: f[1].clone(),
            ssid,
            active: f[3] == "yes",
        });
    }
    // connected first, then in range, then the rest; alphabetical within each
    nets.sort_by_key(|n| (!n.active, !n.in_range, n.name.to_lowercase()));
    nets
}

/// While connected, NetworkManager's cached scan often holds only the current
/// access point, so every other saved network would look out of range. Ask for a
/// fresh scan, give it time to finish, then reload the list.
async fn rescan_saved_networks() -> Vec<SavedNet> {
    run("nmcli", &["device", "wifi", "rescan"]).await;
    tokio::time::sleep(std::time::Duration::from_secs(5)).await;
    load_saved_networks().await
}

async fn connect_saved(uuid: String, name: String) -> Result<String, String> {
    let out = tokio::process::Command::new("nmcli")
        .args(["--wait", "30", "connection", "up", "uuid", &uuid])
        .output()
        .await
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(format!("Connected to {name}."))
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        let err = err.lines().find(|l| !l.trim().is_empty()).unwrap_or("connection failed");
        Err(format!("Couldn't connect to {name}: {}", err.trim_start_matches("Error: ")))
    }
}

async fn disconnect_saved(uuid: String, name: String) -> Result<String, String> {
    let out = tokio::process::Command::new("nmcli")
        .args(["connection", "down", "uuid", &uuid])
        .output()
        .await
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(format!("Disconnected from {name}."))
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        let err = err.lines().find(|l| !l.trim().is_empty()).unwrap_or("disconnect failed");
        Err(format!("Couldn't disconnect from {name}: {}", err.trim_start_matches("Error: ")))
    }
}

/// Instant detection: a long-lived `nmcli monitor` that sleeps until NetworkManager
/// announces a change. Each change triggers a check immediately and one more after the
/// burst of events (connecting -> got IP -> connected) settles. If the listener dies it is restarted after 5 s.
fn nm_events() -> impl cosmic::iced::futures::Stream<Item = Message> {
    use cosmic::iced::futures::SinkExt;
    use tokio::io::{AsyncBufReadExt, BufReader};
    use tokio::time::{sleep, timeout, Instant};

    cosmic::iced::stream::channel(4, async move |mut out: cosmic::iced::futures::channel::mpsc::Sender<Message>| {
        loop {
            let child = tokio::process::Command::new("nmcli")
                .arg("monitor")
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::null())
                .kill_on_drop(true)
                .spawn();
            if let Ok(mut child) = child {
                if let Some(stdout) = child.stdout.take() {
                    let mut lines = BufReader::new(stdout).lines();
                    while let Ok(Some(_)) = lines.next_line().await {
                        // Check right away on the first event...
                        if out.send(Message::NetChanged).await.is_err() {
                            return;
                        }
                        // ...then once more after the burst settles (500 ms quiet, max 2 s),
                        // so the final state (e.g. the new IP from DHCP) is caught too.
                        let started = Instant::now();
                        while started.elapsed() < Duration::from_secs(2) {
                            match timeout(Duration::from_millis(500), lines.next_line()).await {
                                Ok(Ok(Some(_))) => continue,
                                _ => break,
                            }
                        }
                        if out.send(Message::NetChanged).await.is_err() {
                            return;
                        }
                    }
                }
                let _ = child.kill().await;
            }
            sleep(Duration::from_secs(5)).await;
            // We may have missed something while the listener was down.
            if out.send(Message::NetChanged).await.is_err() {
                return;
            }
        }
    })
}

fn ip_matches(ip: Ipv4Addr, rule: &str) -> bool {
    let rule = rule.trim();
    if let Some((net, len)) = rule.split_once('/') {
        let (Ok(net), Ok(len)) = (net.trim().parse::<Ipv4Addr>(), len.trim().parse::<u32>()) else {
            return false;
        };
        if len > 32 {
            return false;
        }
        let mask = if len == 0 { 0 } else { u32::MAX << (32 - len) };
        (u32::from(ip) & mask) == (u32::from(net) & mask)
    } else {
        !rule.is_empty() && ip.to_string().starts_with(rule)
    }
}

fn parse_hex(s: &str, fallback: Color) -> Color {
    let h = s.trim().trim_start_matches('#');
    if h.len() != 6 {
        return fallback;
    }
    match u32::from_str_radix(h, 16) {
        Ok(v) => Color::from_rgb8((v >> 16) as u8, (v >> 8) as u8, v as u8),
        Err(_) => fallback,
    }
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
}

fn panel_wings_path() -> PathBuf {
    home().join(".config/cosmic/com.system76.CosmicPanel.Panel/v1/plugins_wings")
}

fn read_panel_wings() -> String {
    std::fs::read_to_string(panel_wings_path())
        .or_else(|_| std::fs::read_to_string("/usr/share/cosmic/com.system76.CosmicPanel.Panel/v1/plugins_wings"))
        .unwrap_or_default()
}

fn write_panel_wings(content: &str) -> Result<(), String> {
    let path = panel_wings_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("wifi-watch-tmp");
    std::fs::write(&tmp, content).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())
}

/// Insert the applet into the right-hand ("wings" end) list, just before the Network applet.
fn wings_with_applet(cfg: &str) -> Option<String> {
    let me = format!("\"{APP_ID}\"");
    if cfg.contains(&me) {
        return None;
    }
    let net = "\"com.system76.CosmicAppletNetwork\"";
    if let Some(i) = cfg.find(net) {
        let mut out = cfg.to_string();
        out.insert_str(i, &format!("{me}, "));
        return Some(out);
    }
    // Some(([left...],[right...])) -> put first in the right list.
    let first_end = cfg.find(']')?;
    let open = first_end + cfg[first_end..].find('[')?;
    let empty = cfg[open + 1..].trim_start().starts_with(']');
    let mut out = cfg.to_string();
    out.insert_str(open + 1, &if empty { me } else { format!("{me}, ") });
    Some(out)
}

fn wings_without_applet(cfg: &str) -> Option<String> {
    let me = format!("\"{APP_ID}\"");
    if !cfg.contains(&me) {
        return None;
    }
    let mut out = cfg.to_string();
    for pat in [format!("{me}, "), format!("{me},"), format!(", {me}"), format!(",{me}"), me.clone()] {
        out = out.replace(&pat, "");
    }
    Some(out)
}

fn add_to_panel() -> Result<(), String> {
    match wings_with_applet(&read_panel_wings()) {
        Some(new) => write_panel_wings(&new),
        None => Ok(()),
    }
}

fn remove_from_panel() -> Result<(), String> {
    match wings_without_applet(&read_panel_wings()) {
        Some(new) => write_panel_wings(&new),
        None => Ok(()),
    }
}

/// Login hook + app-menu launcher, so the applet can come back after Exit.
fn ensure_helper_files() {
    let Ok(exe) = std::env::current_exe() else { return };
    let exe = exe.display();
    let files = [
        (
            home().join(".config/autostart/dev.local.WifiWatchLogin.desktop"),
            format!(
                "[Desktop Entry]\nType=Application\nName=Wi-Fi Watch (login)\n\
                 Comment=Adds or removes the Wi-Fi Watch applet per its 'start at login' setting\n\
                 Exec={exe} --login\nNoDisplay=true\nX-GNOME-Autostart-enabled=true\n"
            ),
        ),
        (
            home().join(".local/share/applications/dev.local.WifiWatchLauncher.desktop"),
            format!(
                "[Desktop Entry]\nType=Application\nName=Wi-Fi Watch\n\
                 Comment=Show Wi-Fi name and IP in the top panel\n\
                 Exec={exe} --add-to-panel\nIcon=network-wireless-symbolic\nCategories=Network;Utility;\n"
            ),
        ),
    ];
    for (path, content) in files {
        if std::fs::read_to_string(&path).ok().as_deref() != Some(content.as_str()) {
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(&path, content);
        }
    }
}

/// Write the config back to disk, keeping explanatory comments at the top.
fn save_config(c: &Config) -> Result<(), String> {
    let body = toml::to_string(c).map_err(|e| e.to_string())?;
    let header = "# Wi-Fi Watch applet configuration (edit here or click the applet).\n\
# danger_ssids:   exact Wi-Fi names that trigger the red alert\n\
# danger_subnets: \"10.0.0.0/24\" (CIDR range) or \"192.168.50.\" (starts-with)\n\
# format placeholders: {ssid} {ip} {iface}\n\
# mode: \"watch\" (alert on danger lists) or \"trusted\" (alert on all but trusted lists)\n\n";
    let path = config_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(&path, format!("{header}{body}")).map_err(|e| e.to_string())
}

fn split_list(s: &str) -> Vec<String> {
    s.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()
}

/// Returns an error message if a subnet rule can never match.
fn validate_subnet(rule: &str) -> Result<(), String> {
    if let Some((net, len)) = rule.split_once('/') {
        if net.trim().parse::<Ipv4Addr>().is_err() {
            return Err(format!("\"{rule}\": \"{net}\" is not an IPv4 address"));
        }
        match len.trim().parse::<u32>() {
            Ok(n) if n <= 32 => Ok(()),
            _ => Err(format!("\"{rule}\": prefix length must be 0-32")),
        }
    } else if rule.chars().all(|c| c.is_ascii_digit() || c == '.') {
        Ok(())
    } else {
        Err(format!("\"{rule}\": use 10.0.0.0/24 or 10.0.0. style"))
    }
}

/// Unsaved values being edited in the popup.
#[derive(Clone, Debug, Default)]
struct Draft {
    ssids: String,
    subnets: String,
    format: String,
    ignore_case: bool,
    blink: bool,
    poll: String,
    trusted_mode: bool,
    t_ssids: String,
    t_subnets: String,
    require_both: bool,
    t_hw: String,
    history: bool,
}

impl Draft {
    fn from_config(c: &Config) -> Self {
        Self {
            ssids: c.danger_ssids.join(", "),
            subnets: c.danger_subnets.join(", "),
            format: c.format.clone(),
            ignore_case: c.ssid_ignore_case,
            blink: c.blink,
            poll: c.poll_seconds.to_string(),
            trusted_mode: c.mode == "trusted",
            t_ssids: c.trusted_ssids.join(", "),
            t_subnets: c.trusted_subnets.join(", "),
            require_both: c.trusted_require_both,
            t_hw: c.trusted_hw.join(", "),
            history: c.history,
        }
    }
}

struct App {
    core: Core,
    config: Config,
    net: NetState,
    blink_on: bool,
    popup: Option<Id>,
    draft: Draft,
    /// (is_error, message) shown at the bottom of the popup.
    notice: Option<(bool, String)>,
    confirm_exit: bool,
    saved: Vec<SavedNet>,
    saved_labels: Vec<String>,
    selected_net: Option<usize>,
    connecting: Option<String>,
    /// Last state written to the history log (without timestamp), to log only changes.
    last_logged: Option<String>,
    // ----- new layout -----
    page: Page,
    /// "Quiet for 1 hour": (network key, until). Ends early when the network changes.
    quiet: Option<(String, chrono::DateTime<chrono::Local>)>,
    /// Text being typed into the Names / Ranges / Routers inputs.
    chip_in: [String; 3],
    chip_err: Option<(Field, String)>,
    test_name: String,
    test_ip: String,
    poll_in: String,
    blink_in: String,
    format_in: String,
}

#[derive(Clone, Debug)]
enum Message {
    Poll,
    NetChanged,
    Net(NetState),
    Blink,
    Surface(cosmic::surface::Action<Message>),
    PopupClosed(Id),
    EditSsids(String),
    EditSubnets(String),
    EditFormat(String),
    EditPoll(String),
    IgnoreCase(bool),
    BlinkToggle(bool),
    AddCurrentSsid,
    AddCurrentRange,
    Mode(bool),
    EditTSsids(String),
    EditTSubnets(String),
    RequireBoth(bool),
    EditTHw(String),
    AddCurrentRouter,
    HistoryToggle(bool),
    OpenHistory,
    Save,
    Revert,
    SavedNets(Vec<SavedNet>),
    SelectNet(usize),
    ConnectSelected,
    ConnectDone(Result<String, String>),
    OpenConfigFile,
    StartAtLogin(bool),
    AskExit(bool),
    Exit,
    // ----- new layout -----
    Show(Page),
    ConnectNet(usize),
    DisconnectNet(usize),
    TrustCurrent,
    Quiet(bool),
    SetupTrust,
    SetupWatch,
    SetupSkip,
    SetMode(bool),
    SetRequireAll(bool),
    SetIgnoreCase(bool),
    SetBlink(bool),
    EditBlinkMs(String),
    SetFormat(String),
    EditPollNew(String),
    SetHistory(bool),
    /// true = classic layout
    SetUi(bool),
    ChipInput(Field, String),
    ChipAdd(Field),
    ChipAddCurrent(Field),
    ChipRemove(Field, usize),
    TestName(String),
    TestIp(String),
}

/// The alert rules applied to one network state. Used for the live network and for
/// the "Try a network" tester in settings.
struct Eval<'a> {
    c: &'a Config,
    net: &'a NetState,
}

impl<'a> Eval<'a> {
    /// The address shown in the panel: Wi-Fi first, else the first global IPv4.
    fn primary(&self) -> Option<&'a (String, Ipv4Addr)> {
        self.net
            .addrs
            .iter()
            .find(|(i, _)| self.net.wifi_ifaces.contains(i))
            .or_else(|| self.net.addrs.first())
    }

    fn name_in(&self, name: &str, list: &[String]) -> bool {
        let ic = self.c.ssid_ignore_case;
        list.iter().any(|d| if ic { d.to_lowercase() == name.to_lowercase() } else { d == name })
    }

    fn ssid_in(&self, list: &[String]) -> bool {
        self.net.ssid.as_deref().is_some_and(|s| self.name_in(s, list))
    }

    fn ssid_hit(&self) -> bool {
        self.ssid_in(&self.c.danger_ssids)
    }

    fn ip_hit(&self) -> bool {
        self.net.addrs.iter().any(|(_, ip)| self.c.danger_subnets.iter().any(|r| ip_matches(*ip, r)))
    }

    fn trusted_mode(&self) -> bool {
        self.c.mode == "trusted"
    }

    /// Trusted mode: (name trusted, IP trusted, hardware trusted); None = list left empty (not checked).
    /// The IP checked is the one shown in the panel (Wi-Fi first), so e.g. a Docker
    /// bridge address doesn't count against you.
    fn trusted_parts(&self) -> (Option<bool>, Option<bool>, Option<bool>) {
        let c = self.c;
        let name = (!c.trusted_ssids.is_empty()).then(|| self.ssid_in(&c.trusted_ssids));
        let ip = (!c.trusted_subnets.is_empty()).then(|| {
            self.primary().is_some_and(|(_, ip)| c.trusted_subnets.iter().any(|r| ip_matches(*ip, r)))
        });
        let hw = (!c.trusted_hw.is_empty()).then(|| {
            let ours = [self.net.gw_mac.as_ref(), self.net.bssid.as_ref()];
            c.trusted_hw
                .iter()
                .filter_map(|m| normalize_mac(m))
                .any(|m| ours.iter().flatten().any(|o| **o == m))
        });
        (name, ip, hw)
    }

    fn trusted(&self) -> bool {
        let (name, ip, hw) = self.trusted_parts();
        let checks: Vec<bool> = [name, ip, hw].into_iter().flatten().collect();
        if checks.is_empty() {
            false // nothing trusted yet: everything alerts
        } else if self.c.trusted_require_both {
            checks.iter().all(|x| *x)
        } else {
            checks.iter().any(|x| *x)
        }
    }

    fn alert(&self) -> bool {
        if self.trusted_mode() {
            !self.trusted()
        } else {
            self.ssid_hit() || self.ip_hit()
        }
    }

    /// Trusted mode: why the network isn't trusted.
    fn reasons(&self) -> Vec<&'static str> {
        let (name, ip, hw) = self.trusted_parts();
        let mut why = vec![];
        if name == Some(false) {
            why.push("name not trusted");
        }
        if ip == Some(false) {
            why.push("IP not in trusted ranges");
        }
        if hw == Some(false) {
            why.push("router/AP not trusted");
        }
        if name.is_none() && ip.is_none() && hw.is_none() {
            why.push("no trusted networks set yet");
        }
        why
    }

    fn status_text(&self) -> String {
        if !self.trusted_mode() {
            return match (self.ssid_hit(), self.ip_hit()) {
                (true, true) => "⚠ ALERT: watched network name and IP range",
                (true, false) => "⚠ ALERT: watched network name",
                (false, true) => "⚠ ALERT: watched IP range",
                (false, false) => "OK: not a watched network",
            }
            .into();
        }
        if self.trusted() {
            return "OK: trusted network".into();
        }
        format!("⚠ ALERT: {}", self.reasons().join(", "))
    }
}

impl App {
    fn eval(&self) -> Eval<'_> {
        Eval { c: &self.config, net: &self.net }
    }

    fn primary(&self) -> Option<&(String, Ipv4Addr)> {
        self.eval().primary()
    }

    fn trusted_mode(&self) -> bool {
        self.eval().trusted_mode()
    }

    fn alert(&self) -> bool {
        self.eval().alert()
    }

    fn status_text(&self) -> String {
        self.eval().status_text()
    }

    fn log_if_changed(&mut self) {
        if !self.config.history {
            return;
        }
        let status = match (self.trusted_mode(), self.alert()) {
            (true, false) => "TRUSTED  ",
            (true, true) => "UNTRUSTED",
            (false, true) => "WATCHED  ",
            (false, false) => "ok       ",
        };
        let key = format!(
            "{status}  network={}  ip={}  router={}  ap={}",
            self.net.ssid.as_deref().unwrap_or("(none)"),
            self.primary().map(|(_, ip)| ip.to_string()).unwrap_or_else(|| "(none)".into()),
            self.net.gw_mac.as_deref().unwrap_or("(none)"),
            self.net.bssid.as_deref().unwrap_or("(none)"),
        );
        if self.last_logged.as_deref() != Some(key.as_str()) {
            let ts = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
            append_history(&format!("{ts}  {key}"), self.config.history_max_kb);
            self.last_logged = Some(key);
        }
    }

    /// The /24 range of the address shown in the panel, e.g. "192.168.1.0/24".
    fn current_range(&self) -> Option<String> {
        self.primary().map(|(_, ip)| {
            let o = ip.octets();
            format!("{}.{}.{}.0/24", o[0], o[1], o[2])
        })
    }

    fn label(&self) -> String {
        let c = &self.config;
        let (iface, ip) = match self.primary() {
            Some((i, ip)) => (i.clone(), ip.to_string()),
            None => (String::new(), c.no_ip_text.clone()),
        };
        c.format
            .replace("{ssid}", self.net.ssid.as_deref().unwrap_or(&c.no_ssid_text))
            .replace("{ip}", &ip)
            .replace("{iface}", &iface)
    }

    fn save(&mut self) {
        let subnets = split_list(&self.draft.subnets);
        let t_subnets = split_list(&self.draft.t_subnets);
        let mut t_hw = vec![];
        for m in split_list(&self.draft.t_hw) {
            match normalize_mac(&m) {
                Some(n) => t_hw.push(n),
                None => {
                    self.notice = Some((true, format!("\"{m}\" is not a MAC address (aa:bb:cc:dd:ee:ff)")));
                    return;
                }
            }
        }
        if let Some(err) = subnets.iter().chain(&t_subnets).find_map(|r| validate_subnet(r).err()) {
            self.notice = Some((true, err));
            return;
        }
        let poll = match self.draft.poll.trim().parse::<u64>() {
            Ok(n) if (1..=3600).contains(&n) => n,
            _ => {
                self.notice = Some((true, "Check interval must be 1-3600 seconds".into()));
                return;
            }
        };
        let mut c = self.config.clone();
        c.poll_seconds = poll;
        c.danger_ssids = split_list(&self.draft.ssids);
        c.danger_subnets = subnets;
        c.format = if self.draft.format.trim().is_empty() {
            Config::default().format
        } else {
            self.draft.format.clone()
        };
        c.ssid_ignore_case = self.draft.ignore_case;
        c.blink = self.draft.blink;
        c.mode = if self.draft.trusted_mode { "trusted" } else { "watch" }.into();
        c.trusted_ssids = split_list(&self.draft.t_ssids);
        c.trusted_subnets = t_subnets;
        c.trusted_require_both = self.draft.require_both;
        c.trusted_hw = t_hw;
        c.history = self.draft.history;
        match save_config(&c) {
            Ok(()) => {
                self.config = c;
                self.draft = Draft::from_config(&self.config);
                self.notice = Some((false, "Saved.".into()));
                self.log_if_changed();
            }
            Err(e) => self.notice = Some((true, format!("Could not save: {e}"))),
        }
    }

    fn classic_popup_view(&self) -> Element<'_, Message> {
        let d = &self.draft;
        let ip = self.primary().map(|(_, ip)| ip.to_string()).unwrap_or_else(|| "none".into());
        let status = format!(
            "{}  ·  {}   —   {}",
            self.net.ssid.as_deref().unwrap_or("not on Wi-Fi"),
            ip,
            self.status_text()
        );
        let dirty = {
            let saved = Draft::from_config(&self.config);
            saved.ssids != d.ssids
                || saved.subnets != d.subnets
                || saved.format != d.format
                || saved.ignore_case != d.ignore_case
                || saved.blink != d.blink
                || saved.poll != d.poll
                || saved.trusted_mode != d.trusted_mode
                || saved.t_ssids != d.t_ssids
                || saved.t_subnets != d.t_subnets
                || saved.require_both != d.require_both
                || saved.t_hw != d.t_hw
                || saved.history != d.history
        };

        // ---------- left column: what to watch ----------
        let (names, ranges) = if d.trusted_mode { (&d.t_ssids, &d.t_subnets) } else { (&d.ssids, &d.subnets) };
        let mut add_current = button::text("+ Network");
        if let Some(cur) = &self.net.ssid {
            if !split_list(names).iter().any(|x| x.eq_ignore_ascii_case(cur)) {
                add_current = add_current.on_press(Message::AddCurrentSsid);
            }
        }
        let mut add_range = button::text("+ IP range");
        if let Some(r) = self.current_range() {
            if !split_list(ranges).contains(&r) {
                add_range = add_range.on_press(Message::AddCurrentRange);
            }
        }

        let (names_label, ranges_label, names_input, ranges_input) = if d.trusted_mode {
            (
                "Trusted network names (comma-separated; empty = ignore)",
                "Trusted IP ranges (empty = ignore)",
                text_input("HomeWiFi, OfficeWiFi", &d.t_ssids).on_input(Message::EditTSsids),
                text_input("192.168.1.0/24", &d.t_subnets).on_input(Message::EditTSubnets),
            )
        } else {
            (
                "Watched network names (comma-separated)",
                "Watched IP ranges",
                text_input("dangerzone, GuestNet", &d.ssids).on_input(Message::EditSsids),
                text_input("10.0.0.0/24", &d.subnets).on_input(Message::EditSubnets),
            )
        };

        let mut left = column::with_capacity(12)
            .spacing(6)
            .width(Length::FillPortion(1))
            .push(text::heading("Flash red when…"))
            .push(radio("on any network except trusted ones", true, Some(d.trusted_mode), Message::Mode))
            .push(radio("on a watched network (list the bad ones)", false, Some(d.trusted_mode), Message::Mode))
            .push(text::caption(names_label))
            .push(names_input.on_submit(|_| Message::Save))
            .push(text::caption(ranges_label))
            .push(ranges_input.on_submit(|_| Message::Save))
            .push(text::caption("Ranges: 10.0.0.0/24 or starts-with 192.168.50."))
            ;
        if d.trusted_mode {
            let mut add_router = button::text("+ Router");
            if let Some(mac) = &self.net.gw_mac {
                if !split_list(&d.t_hw).iter().any(|x| normalize_mac(x).as_ref() == Some(mac)) {
                    add_router = add_router.on_press(Message::AddCurrentRouter);
                }
            }
            let hw_now = format!(
                "Now: router {} {}  ·  AP {}",
                self.net.gw_ip.map(|i| i.to_string()).unwrap_or_default(),
                self.net.gw_mac.as_deref().unwrap_or("?"),
                self.net.bssid.as_deref().unwrap_or("?")
            );
            left = left
                .push(text::caption("Trusted router / access-point MACs (empty = ignore)"))
                .push(
                    text_input("aa:bb:cc:dd:ee:ff", &d.t_hw)
                        .on_input(Message::EditTHw)
                        .on_submit(|_| Message::Save),
                )
                .push(text::caption(hw_now))
                .push(row::with_capacity(3).spacing(8).push(add_current).push(add_range).push(add_router))
                .push(settings::item(
                    "All filled-in checks must match (off = any one)",
                    toggler(d.require_both).on_toggle(Message::RequireBoth),
                ));
        } else {
            left = left.push(row::with_capacity(2).spacing(8).push(add_current).push(add_range));
        }

        // ---------- right column: display & behaviour ----------
        let right = column::with_capacity(10)
            .spacing(6)
            .width(Length::FillPortion(1))
            .push(text::heading("Display & behaviour"))
            .push(settings::item("Ignore upper/lower case", toggler(d.ignore_case).on_toggle(Message::IgnoreCase)))
            .push(settings::item("Blink (off = solid red)", toggler(d.blink).on_toggle(Message::BlinkToggle)))
            .push(settings::item(
                "Safety re-check (seconds)",
                text_input("60", &d.poll)
                    .on_input(Message::EditPoll)
                    .on_submit(|_| Message::Save)
                    .width(Length::Fixed(80.0)),
            ))
            .push(text::caption("Panel text — {ssid} {ip} {iface}"))
            .push(
                text_input("{ssid}  {ip}", &d.format)
                    .on_input(Message::EditFormat)
                    .on_submit(|_| Message::Save),
            )
            .push(settings::item("Keep a history log", toggler(d.history).on_toggle(Message::HistoryToggle)))
            .push(settings::item(
                "Start automatically at login",
                toggler(self.config.start_at_login).on_toggle(Message::StartAtLogin),
            ))
            .push(text::caption("Switch to a saved Wi-Fi network"))
            .push(
                row::with_capacity(2)
                    .spacing(8)
                    .align_y(cosmic::iced::Alignment::End)
                    .push({
                        // An inline list rather than a dropdown: a dropdown opens its menu as a
                        // separate popup surface, and picking from it could dismiss the whole
                        // applet popup before "Connect" could be clicked.
                        // Show at most 5 rows; more scroll inside the list so the popup
                        // keeps its size and "Connect" stays in view.
                        const ROW_H: f32 = 24.0;
                        const GAP: f32 = 6.0;
                        const MAX_ROWS: usize = 5;
                        let n = self.saved_labels.len();
                        let mut list = column::with_capacity(n.max(1)).spacing(GAP);
                        if n == 0 {
                            list = list.push(text::body("No saved Wi-Fi networks"));
                        }
                        for (i, label) in self.saved_labels.iter().enumerate() {
                            list = list.push(
                                container(radio(text::body(label.clone()), i, self.selected_net, Message::SelectNet))
                                    .height(Length::Fixed(ROW_H))
                                    .align_y(cosmic::iced::Alignment::Center),
                            );
                        }
                        let el: Element<Message> = if n > MAX_ROWS {
                            let h = MAX_ROWS as f32 * ROW_H + (MAX_ROWS - 1) as f32 * GAP;
                            scrollable(container(list).padding([0, 16, 0, 0]))
                                .height(Length::Fixed(h))
                                .width(Length::Fill)
                                .into()
                        } else {
                            container(list).width(Length::Fill).into()
                        };
                        el
                    })
                    .push({
                        let can = self.connecting.is_none()
                            && self.selected_net.and_then(|i| self.saved.get(i)).is_some_and(|n| !n.active);
                        let label = if self.connecting.is_some() { "Connecting…" } else { "Connect" };
                        let b = button::suggested(label);
                        if can { b.on_press(Message::ConnectSelected) } else { b }
                    }),
            );

        // ---------- bottom bar ----------
        let mut save_btn = button::suggested("Save");
        let mut revert_btn = button::standard("Revert");
        if dirty {
            save_btn = save_btn.on_press(Message::Save);
            revert_btn = revert_btn.on_press(Message::Revert);
        }
        let notice: Element<Message> = match &self.notice {
            Some((true, msg)) => text::body(msg.clone())
                .class(cosmic::theme::Text::Color(Color::from_rgb8(0xe0, 0x40, 0x40)))
                .into(),
            Some((false, msg)) => text::body(msg.clone()).into(),
            None if dirty => text::body("Unsaved changes").into(),
            None => text::body("").into(),
        };

        let bottom = if self.confirm_exit {
            let login_note = if self.config.start_at_login {
                "Returns at next login."
            } else {
                "Reopen from Applications → Wi-Fi Watch."
            };
            row::with_capacity(4)
                .spacing(8)
                .align_y(cosmic::iced::Alignment::Center)
                .push(text::body(format!("Exit Wi-Fi Watch? {login_note}")).width(Length::Fill))
                .push(button::standard("Cancel").on_press(Message::AskExit(false)))
                .push(button::destructive("Exit").on_press(Message::Exit))
        } else {
            row::with_capacity(5)
                .spacing(8)
                .align_y(cosmic::iced::Alignment::Center)
                .push(button::destructive("Exit Wi-Fi Watch").on_press(Message::AskExit(true)))
                .push(button::text("Config file").on_press(Message::OpenConfigFile))
                .push(button::text("History").on_press(Message::OpenHistory))
                .push(button::text("New layout").on_press(Message::SetUi(false)))
                .push(container(notice).width(Length::Fill).center_x(Length::Fill))
                .push(revert_btn)
                .push(save_btn)
        };

        let col = column::with_capacity(6)
            .spacing(10)
            .padding([14, 20, 14, 20])
            .push(
                row::with_capacity(2)
                    .spacing(16)
                    .align_y(cosmic::iced::Alignment::Center)
                    .push(text::title4("Wi-Fi Watch"))
                    .push(text::body(status)),
            )
            .push(divider::horizontal::default())
            .push(row::with_capacity(2).spacing(24).push(left).push(right))
            .push(divider::horizontal::default())
            .push(bottom);

        // Scroll bar only as a fallback if the screen is even smaller.
        let w = self.config.popup_width.clamp(300, 1600) as f32;
        let h = self.config.popup_max_height.clamp(200, 2000) as f32;
        let body = container(scrollable::vertical(col)).max_height(h);
        self.core
            .applet
            .popup_container(body)
            .limits(Limits::NONE.min_height(1.0).min_width(w).max_width(w).max_height(h + 4.0))
            .into()
    }
}

// ---------------------------------------------------------------------------
// New popup layout ("ui = new"): a status page first, settings on their own pages,
// and a one-question setup screen on first run. The classic all-in-one popup is
// classic_popup_view(); "ui = classic" brings it back.
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Status,
    Setup,
    Settings(Section),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Section {
    Rules,
    Alert,
    Label,
    History,
    General,
}

impl Section {
    const ALL: [Section; 5] = [Section::Rules, Section::Alert, Section::Label, Section::History, Section::General];

    fn title(self) -> &'static str {
        match self {
            Section::Rules => "Rules",
            Section::Alert => "Alert",
            Section::Label => "Panel label",
            Section::History => "History",
            Section::General => "General",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Section::Rules => "security-high-symbolic",
            Section::Alert => "dialog-warning-symbolic",
            Section::Label => "format-text-plaintext-symbolic",
            Section::History => "document-open-recent-symbolic",
            Section::General => "preferences-system-symbolic",
        }
    }
}

/// One of the editable rule lists. Which config list it means depends on the mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    Names = 0,
    Ranges = 1,
    Routers = 2,
}

fn rule_list(c: &Config, f: Field) -> &Vec<String> {
    match (c.mode == "trusted", f) {
        (true, Field::Names) => &c.trusted_ssids,
        (true, Field::Ranges) => &c.trusted_subnets,
        (false, Field::Names) => &c.danger_ssids,
        (false, Field::Ranges) => &c.danger_subnets,
        (_, Field::Routers) => &c.trusted_hw,
    }
}

fn rule_list_mut(c: &mut Config, f: Field) -> &mut Vec<String> {
    match (c.mode == "trusted", f) {
        (true, Field::Names) => &mut c.trusted_ssids,
        (true, Field::Ranges) => &mut c.trusted_subnets,
        (false, Field::Names) => &mut c.danger_ssids,
        (false, Field::Ranges) => &mut c.danger_subnets,
        (_, Field::Routers) => &mut c.trusted_hw,
    }
}

/// Add `value` to a rule list unless it's already there. Ok(false) = already present.
fn add_rule(c: &mut Config, f: Field, value: &str) -> Result<bool, String> {
    let value = value.trim();
    let value = match f {
        Field::Names => value.to_string(),
        Field::Ranges => {
            validate_subnet(value)?;
            value.to_string()
        }
        Field::Routers => normalize_mac(value).ok_or_else(|| format!("\"{value}\" is not a MAC address (aa:bb:cc:dd:ee:ff)"))?,
    };
    if value.is_empty() {
        return Ok(false);
    }
    let ic = c.ssid_ignore_case;
    let list = rule_list_mut(c, f);
    let present = list.iter().any(|x| match f {
        Field::Names if ic => x.eq_ignore_ascii_case(&value),
        Field::Routers => normalize_mac(x).as_deref() == Some(value.as_str()),
        _ => *x == value,
    });
    if !present {
        list.push(value);
    }
    Ok(!present)
}

fn green() -> Color {
    Color::from_rgb8(0x3f, 0xb9, 0x6f)
}

fn amber() -> Color {
    Color::from_rgb8(0xe0, 0x9b, 0x2d)
}

/// A card tinted with `color`, readable on light and dark themes (the text keeps the theme colour).
fn tinted(color: Color) -> cosmic::theme::Container<'static> {
    cosmic::theme::Container::custom(move |_| iced_container::Style {
        background: Some(Background::Color(Color { a: 0.16, ..color })),
        border: Border { radius: 10.0.into(), width: 1.0, color: Color { a: 0.55, ..color } },
        ..Default::default()
    })
}

fn pill<'a>(label: String, color: Color) -> Element<'a, Message> {
    container(text::caption(label))
        .padding([2, 9])
        .class(cosmic::theme::Container::custom(move |_| iced_container::Style {
            background: Some(Background::Color(Color { a: 0.28, ..color })),
            border: Border { radius: 10.0.into(), ..Default::default() },
            ..Default::default()
        }))
        .into()
}

fn spacer<'a>() -> Element<'a, Message> {
    container(text::body("")).width(Length::Fill).into()
}

fn signal_icon(n: &SavedNet) -> &'static str {
    match n.signal {
        Some(s) if s >= 75 => "network-wireless-signal-excellent-symbolic",
        Some(s) if s >= 50 => "network-wireless-signal-good-symbolic",
        Some(s) if s >= 25 => "network-wireless-signal-ok-symbolic",
        Some(_) => "network-wireless-signal-weak-symbolic",
        None => "network-wireless-signal-none-symbolic",
    }
}

impl App {
    fn new(core: Core, config: Config) -> Self {
        App {
            core,
            draft: Draft::from_config(&config),
            poll_in: config.poll_seconds.to_string(),
            blink_in: config.blink_ms.to_string(),
            format_in: config.format.clone(),
            config,
            net: NetState::default(),
            blink_on: true,
            popup: None,
            notice: None,
            confirm_exit: false,
            saved: vec![],
            saved_labels: vec![],
            selected_net: None,
            connecting: None,
            last_logged: None,
            page: Page::Status,
            quiet: None,
            chip_in: Default::default(),
            chip_err: None,
            test_name: String::new(),
            test_ip: String::new(),
        }
    }

    fn classic(&self) -> bool {
        self.config.ui == "classic"
    }

    /// Change the config and save it at once (the new layout has no Save button).
    fn apply(&mut self, f: impl FnOnce(&mut Config)) {
        let mut c = self.config.clone();
        f(&mut c);
        match save_config(&c) {
            Ok(()) => {
                self.config = c;
                self.draft = Draft::from_config(&self.config);
                self.log_if_changed();
            }
            Err(e) => self.notice = Some((true, format!("Could not save: {e}"))),
        }
    }

    /// Identifies the current network, so "quiet for 1 hour" ends when the network changes.
    fn net_key(&self) -> String {
        format!("{:?}|{:?}", self.net.ssid, self.primary().map(|(_, ip)| *ip))
    }

    fn quieted(&self) -> bool {
        matches!(&self.quiet, Some((k, until)) if *k == self.net_key() && chrono::Local::now() < *until)
    }

    fn current_value(&self, f: Field) -> Option<String> {
        match f {
            Field::Names => self.net.ssid.clone(),
            Field::Ranges => self.current_range(),
            Field::Routers => self.net.gw_mac.clone(),
        }
    }

    /// "trusted" / "not trusted" / "watched" for a saved network, judged by its name only.
    fn name_tag(&self, ssid: &str) -> Option<&'static str> {
        let e = self.eval();
        if e.trusted_mode() {
            (!self.config.trusted_ssids.is_empty())
                .then(|| if e.name_in(ssid, &self.config.trusted_ssids) { "trusted" } else { "not trusted" })
        } else {
            e.name_in(ssid, &self.config.danger_ssids).then_some("watched")
        }
    }

    /// The saved network to offer in "Switch to …": in range, not this one, and OK by name.
    fn switch_candidate(&self) -> Option<usize> {
        self.saved.iter().position(|n| {
            n.in_range
                && !n.active
                && match self.name_tag(&n.ssid) {
                    Some("trusted") => true,
                    None => !self.trusted_mode(),
                    _ => false,
                }
        })
    }

    fn popup_view(&self) -> Element<'_, Message> {
        if self.classic() {
            return self.classic_popup_view();
        }
        let (content, w): (Element<Message>, f32) = match self.page {
            Page::Status => (self.status_page(), 400.0),
            Page::Setup => (self.setup_page(), 400.0),
            Page::Settings(s) => (self.settings_page(s), 720.0),
        };
        let h = self.config.popup_max_height.clamp(200, 2000) as f32;
        let body = container(scrollable::vertical(container(content).padding([14, 16, 14, 16]))).max_height(h);
        self.core
            .applet
            .popup_container(body)
            .limits(Limits::NONE.min_height(1.0).min_width(w).max_width(w).max_height(h + 4.0))
            .into()
    }

    fn notice_view(&self) -> Option<Element<'_, Message>> {
        self.notice.as_ref().map(|(err, msg)| {
            let t = text::body(msg.clone());
            if *err {
                t.class(cosmic::theme::Text::Color(Color::from_rgb8(0xe0, 0x40, 0x40))).into()
            } else {
                t.into()
            }
        })
    }

    fn exit_confirm(&self) -> Element<'_, Message> {
        let login_note = if self.config.start_at_login {
            "It returns at next login."
        } else {
            "Reopen it from Applications → Wi-Fi Watch."
        };
        column::with_capacity(2)
            .spacing(8)
            .push(text::body(format!("Quit Wi-Fi Watch? {login_note}")))
            .push(
                row::with_capacity(3)
                    .spacing(8)
                    .push(spacer())
                    .push(button::standard("Cancel").on_press(Message::AskExit(false)))
                    .push(button::destructive("Quit").on_press(Message::Exit)),
            )
            .into()
    }

    // ---------- status page ----------

    fn status_page(&self) -> Element<'_, Message> {
        let e = self.eval();
        let alert = e.alert();
        let quiet = alert && self.quieted();
        let red = parse_hex(&self.config.alert_background, Color::from_rgb8(0xd0, 0x1b, 0x1b));
        let no_rules = e.trusted_mode() && e.reasons().contains(&"no trusted networks set yet");

        let title = match (e.trusted_mode(), alert) {
            (true, true) if no_rules => "No trusted networks yet",
            (true, true) => "Not a trusted network",
            (true, false) => "Trusted network",
            (false, true) => "Watched network",
            (false, false) => "Not a watched network",
        };
        let (color, icon_name) = if quiet {
            (amber(), "security-medium-symbolic")
        } else if alert {
            (red, "security-low-symbolic")
        } else {
            (green(), "security-high-symbolic")
        };
        let where_ = match (&self.net.ssid, self.primary()) {
            (Some(s), Some((i, ip))) => format!("{s} · {ip} · {i}"),
            (Some(s), None) => format!("{s} · no IP address"),
            (None, Some((i, ip))) => format!("Not on Wi-Fi · {ip} · {i}"),
            (None, None) => "Not connected".into(),
        };

        let mut pills = row::with_capacity(3).spacing(6);
        if e.trusted_mode() {
            let (name, ip, hw) = e.trusted_parts();
            for (label, part) in [("Name", name), ("IP range", ip), ("Router", hw)] {
                if let Some(ok) = part {
                    let mark = if ok { "✓" } else { "✕" };
                    pills = pills.push(pill(format!("{mark} {label}"), if ok { green() } else { red }));
                }
            }
        } else {
            if e.ssid_hit() {
                pills = pills.push(pill("✕ Watched name".into(), red));
            }
            if e.ip_hit() {
                pills = pills.push(pill("✕ Watched IP range".into(), red));
            }
            if !alert {
                pills = pills.push(pill("✓ Not on the watch list".into(), green()));
            }
        }

        let mut card = column::with_capacity(5)
            .spacing(10)
            .push(
                row::with_capacity(2)
                    .spacing(12)
                    .align_y(cosmic::iced::Alignment::Center)
                    .push(cosmic::widget::icon::from_name(icon_name).size(32).icon())
                    .push(column::with_capacity(2).spacing(2).push(text::heading(title)).push(text::caption(where_))),
            )
            .push(pills);
        if self.net.gw_mac.is_some() || self.net.bssid.is_some() {
            card = card.push(text::caption(format!(
                "Router {}  ·  Access point {}",
                self.net.gw_mac.as_deref().unwrap_or("?"),
                self.net.bssid.as_deref().unwrap_or("?")
            )));
        }
        if quiet {
            if let Some((_, until)) = &self.quiet {
                card = card.push(text::caption(format!(
                    "Alert quieted until {} or until the network changes",
                    until.format("%H:%M")
                )));
            }
        }

        let mut col = column::with_capacity(10)
            .spacing(12)
            .push(container(card).padding(14).width(Length::Fill).class(tinted(color)));

        // Fixes, offered only while the alert is on.
        if no_rules {
            col = col.push(
                button::suggested("Set up…").width(Length::Fill).on_press(Message::Show(Page::Setup)),
            );
        } else if alert && !quiet {
            if let Some(i) = self.switch_candidate() {
                let b = button::suggested(format!("Switch to {}", self.saved[i].name)).width(Length::Fill);
                col = col.push(if self.connecting.is_none() { b.on_press(Message::ConnectNet(i)) } else { b });
            }
            let mut r = row::with_capacity(2).spacing(8);
            if e.trusted_mode() && self.net.ssid.is_some() {
                r = r.push(button::standard("Trust this network").width(Length::Fill).on_press(Message::TrustCurrent));
            }
            r = r.push(button::standard("Quiet for 1 hour").width(Length::Fill).on_press(Message::Quiet(true)));
            col = col.push(r);
        } else if quiet {
            col = col.push(button::standard("Alert again now").width(Length::Fill).on_press(Message::Quiet(false)));
        }

        col = col.push(divider::horizontal::default()).push(text::caption("Saved networks"));
        col = col.push(self.network_list());
        if let Some(n) = self.notice_view() {
            col = col.push(n);
        }
        col = col.push(divider::horizontal::default());
        col = col.push(if self.confirm_exit {
            self.exit_confirm()
        } else {
            row::with_capacity(4)
                .spacing(4)
                .align_y(cosmic::iced::Alignment::Center)
                .push(button::text("Settings…").on_press(Message::Show(Page::Settings(Section::Rules))))
                .push(button::text("History").on_press(Message::OpenHistory))
                .push(spacer())
                .push(button::text("Quit").on_press(Message::AskExit(true)))
                .into()
        });
        col.into()
    }

    fn network_list(&self) -> Element<'_, Message> {
        const ROW_H: f32 = 48.0;
        const MAX_ROWS: usize = 5;
        if self.saved.is_empty() {
            return text::body("No saved Wi-Fi networks").into();
        }
        let mut list = column::with_capacity(self.saved.len()).spacing(2);
        for (i, n) in self.saved.iter().enumerate() {
            let mut status = vec![if n.active {
                "Connected"
            } else if n.in_range {
                "In range"
            } else {
                "Out of range"
            }];
            if let Some(tag) = self.name_tag(&n.ssid) {
                status.push(tag);
            }
            let busy = self.connecting.is_some();
            let this_busy = self.connecting.as_deref() == Some(n.name.as_str());
            if this_busy && !n.active {
                status = vec!["Connecting…"];
            }
            // Only the connected network gets a button; the others are joined by
            // clicking their row, like COSMIC's own Wi-Fi list.
            let action: Option<Element<Message>> = if this_busy && n.active {
                Some(button::text("Disconnecting…").into())
            } else if n.active {
                let b = button::text("Disconnect");
                Some(if busy { b } else { b.on_press(Message::DisconnectNet(i)) }.into())
            } else {
                None
            };
            let name = if n.ssid.is_empty() || n.ssid == n.name {
                n.name.clone()
            } else {
                format!("{} ({})", n.name, n.ssid)
            };
            let mut r = row::with_capacity(3)
                .spacing(12)
                .align_y(cosmic::iced::Alignment::Center)
                .push(cosmic::widget::icon::from_name(signal_icon(n)).size(18).icon())
                .push(
                    column::with_capacity(2)
                        .width(Length::Fill)
                        .push(text::body(name))
                        .push(text::caption(status.join(" · "))),
                );
            if let Some(a) = action {
                r = r.push(a);
            }
            if n.active {
                // no background: like COSMIC's own list, "Connected" marks it
                list = list.push(
                    container(r).padding([4, 8]).height(Length::Fixed(ROW_H)).align_y(cosmic::iced::Alignment::Center),
                );
            } else {
                // Clickable even when the last scan didn't see it: scan results go
                // stale while connected, and NetworkManager will say if it's not found.
                let item = button::custom(container(r).height(Length::Fill).align_y(cosmic::iced::Alignment::Center))
                    // the same style as COSMIC's own applet menus: highlights on hover
                    .class(cosmic::theme::Button::AppletMenu)
                    .padding([4, 8])
                    .height(Length::Fixed(ROW_H))
                    .width(Length::Fill);
                list = list.push(if busy { item } else { item.on_press(Message::ConnectNet(i)) });
            }
        }
        if self.saved.len() > MAX_ROWS {
            scrollable(container(list).padding([0, 12, 0, 0]))
                .height(Length::Fixed(MAX_ROWS as f32 * (ROW_H + 2.0)))
                .width(Length::Fill)
                .into()
        } else {
            list.into()
        }
    }

    // ---------- first run ----------

    fn setup_page(&self) -> Element<'_, Message> {
        let big = |title: &'static str, sub: &'static str, suggested: bool, msg: Message| {
            button::custom(column::with_capacity(2).spacing(2).push(text::heading(title)).push(text::caption(sub)))
                .class(if suggested { cosmic::theme::Button::Suggested } else { cosmic::theme::Button::Standard })
                .padding([10, 14])
                .width(Length::Fill)
                .on_press(msg)
        };
        let mut col = column::with_capacity(6).spacing(12).push(text::title4("Set up Wi-Fi Watch"));
        match (&self.net.ssid, self.primary()) {
            (Some(ssid), ip) => {
                let ip = ip.map(|(_, ip)| format!(" ({ip})")).unwrap_or_default();
                col = col
                    .push(text::body(format!("You're on {ssid}{ip}. How should Wi-Fi Watch treat it?")))
                    .push(big(
                        "Trust it, alert everywhere else",
                        "Saves its name, IP range and router",
                        true,
                        Message::SetupTrust,
                    ))
                    .push(big("Alert while I'm on it", "For a lab or test network", false, Message::SetupWatch));
            }
            (None, _) => {
                col = col.push(text::body(
                    "You're not on Wi-Fi right now. Connect to a network you trust, then open this again.",
                ));
            }
        }
        col.push(button::text("Just show the network name for now").on_press(Message::SetupSkip))
            .push(text::caption("You can change this later in Settings."))
            .into()
    }

    // ---------- settings ----------

    fn settings_page(&self, section: Section) -> Element<'_, Message> {
        let mut nav = column::with_capacity(Section::ALL.len()).spacing(2).width(Length::Fixed(170.0));
        for s in Section::ALL {
            nav = nav.push(
                button::custom(
                    row::with_capacity(2)
                        .spacing(10)
                        .align_y(cosmic::iced::Alignment::Center)
                        .push(cosmic::widget::icon::from_name(s.icon()).size(16).icon())
                        .push(text::body(s.title())),
                )
                .class(cosmic::theme::Button::ListItem([8.0; 4]))
                .selected(s == section)
                .padding([8, 12])
                .width(Length::Fill)
                .on_press(Message::Show(Page::Settings(s))),
            );
        }
        let content: Element<Message> = match section {
            Section::Rules => self.rules_settings(),
            Section::Alert => self.alert_settings(),
            Section::Label => self.label_settings(),
            Section::History => self.history_settings(),
            Section::General => self.general_settings(),
        };
        let mut right = column::with_capacity(3).spacing(14).width(Length::Fill).push(text::title4(section.title())).push(content);
        if let Some(n) = self.notice_view() {
            right = right.push(n);
        }
        column::with_capacity(2)
            .spacing(12)
            .push(
                row::with_capacity(2)
                    .spacing(8)
                    .align_y(cosmic::iced::Alignment::Center)
                    .push(
                        button::icon(cosmic::widget::icon::from_name("go-previous-symbolic"))
                            .on_press(Message::Show(Page::Status)),
                    )
                    .push(text::heading("Wi-Fi Watch settings")),
            )
            .push(row::with_capacity(2).spacing(20).push(nav).push(right))
            .into()
    }

    fn chips(&self, f: Field) -> Element<'_, Message> {
        let list = rule_list(&self.config, f);
        if list.is_empty() {
            return text::caption("None yet. An empty list is ignored.").into();
        }
        let chips: Vec<Element<Message>> = list
            .iter()
            .enumerate()
            .map(|(i, v)| {
                container(
                    row::with_capacity(2)
                        .spacing(2)
                        .align_y(cosmic::iced::Alignment::Center)
                        .push(text::body(v.clone()))
                        .push(
                            button::icon(cosmic::widget::icon::from_name("window-close-symbolic"))
                                .extra_small()
                                .on_press(Message::ChipRemove(f, i)),
                        ),
                )
                .padding([0, 2, 0, 10])
                .class(cosmic::theme::Container::Card)
                .into()
            })
            .collect();
        cosmic::widget::flex_row(chips).column_spacing(6).row_spacing(6).into()
    }

    fn chip_editor(&self, f: Field, title: &'static str, placeholder: &'static str) -> Element<'_, Message> {
        let mut input = row::with_capacity(3)
            .spacing(8)
            .align_y(cosmic::iced::Alignment::Center)
            .push(
                text_input(placeholder, &self.chip_in[f as usize])
                    .on_input(move |v| Message::ChipInput(f, v))
                    .on_submit(move |_| Message::ChipAdd(f))
                    .width(Length::Fill),
            )
            .push(button::standard("Add").on_press(Message::ChipAdd(f)));
        if let Some(cur) = self.current_value(f) {
            let present = {
                let mut c = self.config.clone();
                add_rule(&mut c, f, &cur) == Ok(false)
            };
            if !present {
                let label = if f == Field::Routers { "+ This router".to_string() } else { format!("+ {cur}") };
                input = input.push(button::text(label).on_press(Message::ChipAddCurrent(f)));
            }
        }
        let mut sec = settings::section().title(title).add(self.chips(f)).add(input);
        if let Some((ef, msg)) = &self.chip_err {
            if *ef == f {
                sec = sec.add(
                    text::caption(msg.clone()).class(cosmic::theme::Text::Color(Color::from_rgb8(0xe0, 0x40, 0x40))),
                );
            }
        }
        sec.into()
    }

    fn rules_settings(&self) -> Element<'_, Message> {
        let trusted = self.trusted_mode();
        let mode_card = |sel: bool, title: &'static str, sub: &'static str, v: bool| {
            button::custom(column::with_capacity(2).spacing(2).push(text::heading(title)).push(text::caption(sub)))
                .class(if sel { cosmic::theme::Button::Suggested } else { cosmic::theme::Button::Standard })
                .padding([10, 12])
                .width(Length::Fill)
                .on_press(Message::SetMode(v))
        };
        let now = format!(
            "Right now: {}  —  {}",
            self.net.ssid.as_deref().unwrap_or("not on Wi-Fi"),
            self.status_text()
        );
        let mut col = column::with_capacity(8)
            .spacing(14)
            .push(text::caption(now))
            .push(text::body("Flash the panel label red when…"))
            .push(
                row::with_capacity(2)
                    .spacing(10)
                    .push(mode_card(trusted, "I'm not on a trusted network", "Best for laptops that travel", true))
                    .push(mode_card(!trusted, "I'm on a watched network", "Best for a test lab you might forget", false)),
            );
        if trusted {
            col = col
                .push(self.chip_editor(Field::Names, "Trusted network names", "HomeWiFi"))
                .push(self.chip_editor(Field::Ranges, "Trusted IP ranges", "192.168.1.0/24 or 192.168.1."))
                .push(self.chip_editor(Field::Routers, "Trusted routers and access points", "aa:bb:cc:dd:ee:ff"));
        } else {
            col = col
                .push(self.chip_editor(Field::Names, "Watched network names", "dangerzone"))
                .push(self.chip_editor(Field::Ranges, "Watched IP ranges", "10.0.0.0/24 or 10.0.0."));
        }
        let mut opts = settings::section().title("Matching");
        if trusted {
            opts = opts.add(settings::item(
                "Every filled-in list must match (off = any one)",
                toggler(self.config.trusted_require_both).on_toggle(Message::SetRequireAll),
            ));
        }
        opts = opts.add(settings::item(
            "Ignore upper/lower case in names",
            toggler(self.config.ssid_ignore_case).on_toggle(Message::SetIgnoreCase),
        ));
        col.push(opts).push(self.tester()).into()
    }

    fn tester(&self) -> Element<'_, Message> {
        let ip = self.test_ip.trim();
        let result = if self.test_name.trim().is_empty() && ip.is_empty() {
            "Type a network name and/or address to see whether it would alert.".to_string()
        } else {
            match (ip.is_empty(), ip.parse::<Ipv4Addr>()) {
                (false, Err(_)) => format!("\"{ip}\" is not an IPv4 address"),
                (_, parsed) => {
                    let net = NetState {
                        ssid: Some(self.test_name.trim().to_string()).filter(|s| !s.is_empty()),
                        addrs: parsed.ok().map(|a| ("wlan0".to_string(), a)).into_iter().collect(),
                        wifi_ifaces: vec!["wlan0".into()],
                        ..Default::default()
                    };
                    let e = Eval { c: &self.config, net: &net };
                    let mut r = if e.alert() {
                        format!("Would alert. {}", e.status_text().trim_start_matches("⚠ ALERT: "))
                    } else {
                        "Would not alert.".to_string()
                    };
                    if e.trusted_mode() && !self.config.trusted_hw.is_empty() {
                        r.push_str(" (A test network has no router, so the router check fails here.)");
                    }
                    r
                }
            }
        };
        settings::section()
            .title("Try a network")
            .add(
                row::with_capacity(2)
                    .spacing(8)
                    .push(text_input("Network name", &self.test_name).on_input(Message::TestName).width(Length::Fill))
                    .push(text_input("IP address", &self.test_ip).on_input(Message::TestIp).width(Length::Fill)),
            )
            .add(text::body(result))
            .into()
    }

    fn alert_settings(&self) -> Element<'_, Message> {
        settings::section()
            .add(settings::item("Blink (off = solid red)", toggler(self.config.blink).on_toggle(Message::SetBlink)))
            .add(settings::item(
                "Blink speed (milliseconds, 100-5000)",
                text_input("500", &self.blink_in).on_input(Message::EditBlinkMs).width(Length::Fixed(90.0)),
            ))
            .add(text::caption(
                "\"Quiet for 1 hour\" in the popup turns the alert amber and stops the blinking until the hour is up or the network changes.",
            ))
            .into()
    }

    fn label_settings(&self) -> Element<'_, Message> {
        let presets = [("Name + IP", "{ssid}  {ip}"), ("Name", "{ssid}"), ("IP", "{ip}"), ("Interface + IP", "{iface} {ip}")];
        let mut pr = row::with_capacity(presets.len()).spacing(6);
        for (label, fmt) in presets {
            let b = button::standard(label);
            pr = pr.push(if self.format_in == fmt { b } else { b.on_press(Message::SetFormat(fmt.into())) });
        }
        settings::section()
            .add(
                column::with_capacity(3)
                    .spacing(6)
                    .push(text::caption("Text shown in the panel. Placeholders: {ssid} {ip} {iface}"))
                    .push(text_input("{ssid}  {ip}", &self.format_in).on_input(Message::SetFormat).width(Length::Fill))
                    .push(text::caption(format!("Preview: {}", self.label()))),
            )
            .add(pr)
            .into()
    }

    fn history_settings(&self) -> Element<'_, Message> {
        settings::section()
            .add(settings::item("Keep a history log", toggler(self.config.history).on_toggle(Message::SetHistory)))
            .add(text::caption(format!(
                "Every network change goes to {}. It rotates at {} KB.",
                history_path().display(),
                self.config.history_max_kb
            )))
            .add(button::standard("Open history").on_press(Message::OpenHistory))
            .into()
    }

    fn general_settings(&self) -> Element<'_, Message> {
        let classic = self.classic();
        let mut col = column::with_capacity(4)
            .spacing(14)
            .push(
                settings::section()
                    .add(settings::item(
                        "Start automatically at login",
                        toggler(self.config.start_at_login).on_toggle(Message::StartAtLogin),
                    ))
                    .add(settings::item(
                        "Safety re-check (seconds)",
                        text_input("60", &self.poll_in).on_input(Message::EditPollNew).width(Length::Fixed(90.0)),
                    )),
            )
            .push(
                settings::section()
                    .title("Popup layout")
                    .add(radio("Status first, settings on their own pages", false, Some(classic), Message::SetUi))
                    .add(radio("Classic: every setting in one window", true, Some(classic), Message::SetUi)),
            )
            .push(
                row::with_capacity(3)
                    .spacing(8)
                    .push(button::standard("Open config file").on_press(Message::OpenConfigFile))
                    .push(button::standard("Run setup again").on_press(Message::Show(Page::Setup))),
            );
        col = col.push(if self.confirm_exit {
            self.exit_confirm()
        } else {
            button::destructive("Quit Wi-Fi Watch").on_press(Message::AskExit(true)).into()
        });
        col.into()
    }
}

impl cosmic::Application for App {
    type Executor = cosmic::executor::Default;
    type Flags = ();
    type Message = Message;
    const APP_ID: &'static str = APP_ID;

    fn core(&self) -> &Core {
        &self.core
    }
    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(core: Core, _: ()) -> (Self, Task<Message>) {
        let config = load_config();
        let app = App::new(core, config);
        ensure_helper_files();
        (app, cosmic::task::future(async { Message::Net(probe().await) }))
    }

    fn on_close_requested(&self, id: Id) -> Option<Message> {
        Some(Message::PopupClosed(id))
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Poll => {
                self.config = load_config();
                return cosmic::task::future(async { Message::Net(probe().await) });
            }
            Message::NetChanged => {
                let mut tasks = vec![cosmic::task::future(async { Message::Net(probe().await) })];
                if self.popup.is_some() {
                    tasks.push(cosmic::task::future(async { Message::SavedNets(load_saved_networks().await) }));
                }
                return Task::batch(tasks);
            }
            Message::Net(n) => {
                self.net = n;
                if self.quiet.as_ref().is_some_and(|(k, _)| *k != self.net_key()) {
                    self.quiet = None;
                }
                self.log_if_changed();
            }
            Message::Blink => self.blink_on = !self.blink_on,
            Message::Surface(a) => {
                // Also re-check the network now, so the popup status is fresh
                // even with a long check interval.
                return Task::batch([
                    cosmic::task::message(cosmic::Action::Surface(a)),
                    cosmic::task::future(async { Message::Net(probe().await) }),
                    cosmic::task::future(async { Message::SavedNets(load_saved_networks().await) }),
                    cosmic::task::future(async { Message::SavedNets(rescan_saved_networks().await) }),
                ]);
            }
            Message::PopupClosed(id) => {
                if self.popup == Some(id) {
                    self.popup = None;
                }
            }
            Message::EditSsids(v) => self.draft.ssids = v,
            Message::EditSubnets(v) => self.draft.subnets = v,
            Message::EditFormat(v) => self.draft.format = v,
            Message::EditPoll(v) => self.draft.poll = v.chars().filter(char::is_ascii_digit).take(4).collect(),
            Message::IgnoreCase(v) => self.draft.ignore_case = v,
            Message::BlinkToggle(v) => self.draft.blink = v,
            Message::AddCurrentSsid => {
                if let Some(cur) = self.net.ssid.clone() {
                    let field = if self.draft.trusted_mode { &mut self.draft.t_ssids } else { &mut self.draft.ssids };
                    let mut list = split_list(field);
                    list.push(cur);
                    *field = list.join(", ");
                }
            }
            Message::AddCurrentRange => {
                if let Some(range) = self.current_range() {
                    let field = if self.draft.trusted_mode { &mut self.draft.t_subnets } else { &mut self.draft.subnets };
                    let mut list = split_list(field);
                    list.push(range);
                    *field = list.join(", ");
                }
            }
            Message::Mode(v) => self.draft.trusted_mode = v,
            Message::EditTSsids(v) => self.draft.t_ssids = v,
            Message::EditTSubnets(v) => self.draft.t_subnets = v,
            Message::RequireBoth(v) => self.draft.require_both = v,
            Message::EditTHw(v) => self.draft.t_hw = v,
            Message::AddCurrentRouter => {
                if let Some(mac) = self.net.gw_mac.clone() {
                    let mut list = split_list(&self.draft.t_hw);
                    list.push(mac);
                    self.draft.t_hw = list.join(", ");
                }
            }
            Message::HistoryToggle(v) => self.draft.history = v,
            Message::OpenHistory => {
                let path = history_path();
                if !path.exists() {
                    append_history("# Wi-Fi Watch history (time, status, network, IP, router MAC, access point)", 1024);
                }
                open_in_editor(&path);
            }
            Message::Save => self.save(),
            Message::Revert => {
                self.draft = Draft::from_config(&self.config);
                self.notice = None;
            }
            Message::SavedNets(nets) => {
                // keep the same network selected across refreshes
                let keep = self.selected_net.and_then(|i| self.saved.get(i)).map(|n| n.uuid.clone());
                self.saved_labels = nets.iter().map(SavedNet::label).collect();
                self.selected_net = keep.and_then(|u| nets.iter().position(|n| n.uuid == u));
                self.saved = nets;
            }
            Message::SelectNet(i) => self.selected_net = Some(i),
            Message::ConnectSelected => {
                if let Some(n) = self.selected_net.and_then(|i| self.saved.get(i)).cloned() {
                    self.connecting = Some(n.name.clone());
                    self.notice = Some((false, format!("Connecting to {}…", n.name)));
                    return cosmic::task::future(async move { Message::ConnectDone(connect_saved(n.uuid, n.name).await) });
                }
            }
            Message::ConnectDone(r) => {
                self.connecting = None;
                self.notice = Some(match r {
                    Ok(m) => (false, m),
                    Err(e) => (true, e),
                });
                return Task::batch([
                    cosmic::task::future(async { Message::Net(probe().await) }),
                    cosmic::task::future(async { Message::SavedNets(load_saved_networks().await) }),
                ]);
            }
            Message::OpenConfigFile => open_in_editor(&config_path()),
            Message::StartAtLogin(v) => {
                // Applies immediately; keep any unsaved edits in the popup.
                let mut c = load_config();
                c.start_at_login = v;
                match save_config(&c) {
                    Ok(()) => self.config.start_at_login = v,
                    Err(e) => self.notice = Some((true, format!("Could not save: {e}"))),
                }
            }
            Message::Show(p) => {
                self.page = p;
                self.notice = None;
                self.chip_err = None;
                self.confirm_exit = false;
                self.poll_in = self.config.poll_seconds.to_string();
                self.blink_in = self.config.blink_ms.to_string();
                self.format_in = self.config.format.clone();
            }
            Message::ConnectNet(i) => {
                self.selected_net = Some(i);
                return self.update(Message::ConnectSelected);
            }
            Message::DisconnectNet(i) => {
                if let Some(n) = self.saved.get(i).cloned() {
                    self.connecting = Some(n.name.clone());
                    self.notice = None;
                    return cosmic::task::future(async move {
                        Message::ConnectDone(disconnect_saved(n.uuid, n.name).await)
                    });
                }
            }
            Message::TrustCurrent => {
                let values: Vec<(Field, String)> = [Field::Names, Field::Ranges, Field::Routers]
                    .into_iter()
                    .filter_map(|f| self.current_value(f).map(|v| (f, v)))
                    .collect();
                self.apply(|c| {
                    for (f, v) in &values {
                        let _ = add_rule(c, *f, v);
                    }
                });
                if !self.alert() {
                    self.notice = Some((false, format!("{} is now trusted.", self.net.ssid.as_deref().unwrap_or("This network"))));
                } else {
                    // e.g. "every list must match" with other trusted networks' entries: say what's still missing
                    self.notice = Some((false, format!("Added. Still alerting: {}.", self.eval().reasons().join(", "))));
                }
            }
            Message::Quiet(on) => {
                self.quiet = on.then(|| (self.net_key(), chrono::Local::now() + chrono::Duration::hours(1)));
            }
            Message::SetupTrust | Message::SetupWatch => {
                let trust = matches!(message, Message::SetupTrust);
                let values: Vec<(Field, String)> = [Field::Names, Field::Ranges, Field::Routers]
                    .into_iter()
                    .filter(|f| trust || *f != Field::Routers)
                    .filter_map(|f| self.current_value(f).map(|v| (f, v)))
                    .collect();
                self.apply(|c| {
                    c.setup_done = true;
                    c.mode = if trust { "trusted" } else { "watch" }.into();
                    if !trust {
                        // replace the example entries from the default config
                        let d = Config::default();
                        if c.danger_ssids == d.danger_ssids {
                            c.danger_ssids.clear();
                        }
                        if c.danger_subnets == d.danger_subnets {
                            c.danger_subnets.clear();
                        }
                    }
                    for (f, v) in &values {
                        let _ = add_rule(c, *f, v);
                    }
                });
                self.page = Page::Status;
            }
            Message::SetupSkip => {
                self.apply(|c| c.setup_done = true);
                self.page = Page::Status;
            }
            Message::SetMode(v) => self.apply(|c| c.mode = if v { "trusted" } else { "watch" }.into()),
            Message::SetRequireAll(v) => self.apply(|c| c.trusted_require_both = v),
            Message::SetIgnoreCase(v) => self.apply(|c| c.ssid_ignore_case = v),
            Message::SetBlink(v) => self.apply(|c| c.blink = v),
            Message::EditBlinkMs(v) => {
                self.blink_in = v.chars().filter(char::is_ascii_digit).take(4).collect();
                match self.blink_in.parse::<u64>() {
                    Ok(n) if (100..=5000).contains(&n) => self.apply(|c| c.blink_ms = n),
                    _ => {}
                }
            }
            Message::SetFormat(v) => {
                self.format_in = v.clone();
                if !v.trim().is_empty() {
                    self.apply(|c| c.format = v);
                }
            }
            Message::EditPollNew(v) => {
                self.poll_in = v.chars().filter(char::is_ascii_digit).take(4).collect();
                match self.poll_in.parse::<u64>() {
                    Ok(n) if (1..=3600).contains(&n) => self.apply(|c| c.poll_seconds = n),
                    _ => {}
                }
            }
            Message::SetHistory(v) => self.apply(|c| c.history = v),
            Message::SetUi(classic) => {
                self.apply(|c| c.ui = if classic { "classic" } else { "new" }.into());
                self.page = Page::Status;
                self.notice = None;
                self.confirm_exit = false;
            }
            Message::ChipInput(f, v) => {
                self.chip_in[f as usize] = v;
                if self.chip_err.as_ref().is_some_and(|(ef, _)| *ef == f) {
                    self.chip_err = None;
                }
            }
            Message::ChipAdd(f) => {
                let mut c = self.config.clone();
                // A comma-separated paste adds several at once.
                let items = split_list(&self.chip_in[f as usize]);
                match items.iter().try_for_each(|v| add_rule(&mut c, f, v).map(|_| ())) {
                    Ok(()) => {
                        self.apply(|cfg| *cfg = c);
                        self.chip_in[f as usize].clear();
                        self.chip_err = None;
                    }
                    Err(e) => self.chip_err = Some((f, e)),
                }
            }
            Message::ChipAddCurrent(f) => {
                if let Some(v) = self.current_value(f) {
                    let mut c = self.config.clone();
                    match add_rule(&mut c, f, &v) {
                        Ok(_) => self.apply(|cfg| *cfg = c),
                        Err(e) => self.chip_err = Some((f, e)),
                    }
                }
            }
            Message::ChipRemove(f, i) => self.apply(|c| {
                let list = rule_list_mut(c, f);
                if i < list.len() {
                    list.remove(i);
                }
            }),
            Message::TestName(v) => self.test_name = v,
            Message::TestIp(v) => self.test_ip = v,
            Message::AskExit(v) => self.confirm_exit = v,
            Message::Exit => {
                // The panel restarts applets that merely exit, so take it out of the
                // panel layout; the panel then stops this process.
                if let Err(e) = remove_from_panel() {
                    self.notice = Some((true, format!("Could not exit: {e}")));
                    self.confirm_exit = false;
                }
            }
        }
        Task::none()
    }

    fn subscription(&self) -> Subscription<Message> {
        // Safety-net check (also reloads the config file); network changes arrive instantly via nm_events.
        let poll = time::every(Duration::from_secs(self.config.poll_seconds.max(1))).map(|_| Message::Poll);
        let events = Subscription::run(nm_events);
        if self.alert() && self.config.blink && !self.quieted() {
            let blink = time::every(Duration::from_millis(self.config.blink_ms.max(100))).map(|_| Message::Blink);
            Subscription::batch([poll, events, blink])
        } else {
            Subscription::batch([poll, events])
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let quiet = self.alert() && self.quieted();
        let alert_lit = self.alert() && !quiet && (!self.config.blink || self.blink_on);
        let label = self.core.applet.text(self.label());

        let inner: Element<Message> = if quiet {
            container(label)
                .padding([2, 8])
                .class(cosmic::theme::Container::custom(|_| iced_container::Style {
                    background: Some(Background::Color(amber())),
                    text_color: Some(Color::from_rgb8(0x1b, 0x1b, 0x1b)),
                    border: Border { radius: 6.0.into(), ..Default::default() },
                    ..Default::default()
                }))
                .into()
        } else if alert_lit {
            let bg = parse_hex(&self.config.alert_background, Color::from_rgb8(0xd0, 0x1b, 0x1b));
            let fg = parse_hex(&self.config.alert_text, Color::WHITE);
            container(label)
                .padding([2, 8])
                .class(cosmic::theme::Container::custom(move |_| iced_container::Style {
                    background: Some(Background::Color(bg)),
                    text_color: Some(fg),
                    border: Border { radius: 6.0.into(), ..Default::default() },
                    ..Default::default()
                }))
                .into()
        } else {
            container(label).padding([2, 8]).into()
        };

        let have_popup = self.popup;
        let btn = self
            .core
            .applet
            .button_from_element(inner, false)
            .width(Length::Shrink)
            .on_press_with_rectangle(move |offset, bounds| {
                if let Some(id) = have_popup {
                    Message::Surface(destroy_popup(id))
                } else {
                    Message::Surface(app_popup::<App>(
                        |_| Default::default(),
                        move |state: &mut App| {
                            let new_id = Id::unique();
                            state.popup = Some(new_id);
                            state.draft = Draft::from_config(&state.config);
                            state.notice = None;
                            state.confirm_exit = false;
                            state.page = if state.config.setup_done { Page::Status } else { Page::Setup };
                            state.chip_err = None;
                            let mut ps = state.core.applet.get_popup_settings(
                                state.core.main_window_id().unwrap(),
                                new_id,
                                None,
                                None,
                                None,
                            );
                            ps.positioner.anchor_rect = Rectangle {
                                x: (bounds.x - offset.x) as i32,
                                y: (bounds.y - offset.y) as i32,
                                width: bounds.width as i32,
                                height: bounds.height as i32,
                            };
                            ps
                        },
                        Some(Box::new(|state: &App| state.popup_view().map(cosmic::Action::App))),
                    ))
                }
            });

        self.core.applet.autosize_window(btn).into()
    }

    fn view_window(&self, _id: Id) -> Element<'_, Message> {
        "".into()
    }

    fn style(&self) -> Option<cosmic::iced::theme::Style> {
        Some(cosmic::applet::style())
    }
}

fn main() -> cosmic::iced::Result {
    let arg = std::env::args().nth(1);
    let cli = |r: Result<(), String>| {
        if let Err(e) = r {
            eprintln!("wifi-watch: {e}");
            std::process::exit(1);
        }
        std::process::exit(0);
    };
    match arg.as_deref() {
        Some("--add-to-panel") => cli(add_to_panel()),
        Some("--remove-from-panel") => cli(remove_from_panel()),
        Some("--login") => cli(if load_config().start_at_login { add_to_panel() } else { remove_from_panel() }),
        Some("--help" | "-h") => {
            println!("cosmic-applet-wifi-watch [--add-to-panel | --remove-from-panel | --login]");
            std::process::exit(0);
        }
        _ => {}
    }
    cosmic::applet::run::<App>(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cidr() {
        assert!(ip_matches("10.0.0.42".parse().unwrap(), "10.0.0.0/24"));
        assert!(!ip_matches("10.0.1.42".parse().unwrap(), "10.0.0.0/24"));
        assert!(ip_matches("192.168.50.3".parse().unwrap(), "192.168.50."));
        assert!(ip_matches("1.2.3.4".parse().unwrap(), "0.0.0.0/0"));
    }
    #[test]
    fn default_config_parses() {
        let c: Config = toml::from_str(DEFAULT_CONFIG).unwrap();
        assert_eq!(c.danger_ssids, vec!["dangerzone"]);
        let _ = load_config();
    }
    #[test]
    fn subnet_validation() {
        assert!(validate_subnet("10.0.0.0/24").is_ok());
        assert!(validate_subnet("192.168.50.").is_ok());
        assert!(validate_subnet("10.0.0.0/33").is_err());
        assert!(validate_subnet("ten.0/8").is_err());
        assert!(validate_subnet("hello").is_err());
    }
    #[test]
    fn roundtrip() {
        let c = Config::default();
        let s = toml::to_string(&c).unwrap();
        let back: Config = toml::from_str(&s).unwrap();
        assert_eq!(back.danger_subnets, c.danger_subnets);
    }
    #[test]
    fn panel_edit() {
        let base = r#"Some((["a"],["x", "com.system76.CosmicAppletNetwork", "y"]))"#;
        let added = wings_with_applet(base).unwrap();
        assert_eq!(added, format!(r#"Some((["a"],["x", "{APP_ID}", "com.system76.CosmicAppletNetwork", "y"]))"#));
        assert!(wings_with_applet(&added).is_none());
        assert_eq!(wings_without_applet(&added).unwrap(), base);
        let no_net = r#"Some((["a"], ["b"]))"#;
        let added = wings_with_applet(no_net).unwrap();
        assert_eq!(added, format!(r#"Some((["a"], ["{APP_ID}", "b"]))"#));
        assert_eq!(wings_without_applet(&added).unwrap(), no_net);
        let empty = r#"Some(([],[]))"#;
        let added = wings_with_applet(empty).unwrap();
        assert_eq!(added, format!(r#"Some(([],["{APP_ID}"]))"#));
        assert_eq!(wings_without_applet(&added).unwrap(), empty);
    }
    fn app_with(cfg: Config, ssid: Option<&str>, ips: &[(&str, &str)]) -> App {
        let mut a = App::new(Core::default(), cfg);
        a.net = NetState {
            ssid: ssid.map(String::from),
            addrs: ips.iter().map(|(i, a)| (i.to_string(), a.parse().unwrap())).collect(),
            wifi_ifaces: vec!["wlan0".into()],
            ..Default::default()
        };
        a
    }

    #[test]
    fn trusted_mode() {
        let mut c = Config::default();
        c.mode = "trusted".into();
        let home = [("wlan0", "192.168.1.5"), ("docker0", "172.17.0.1")];
        // nothing trusted yet -> alert
        assert!(app_with(c.clone(), Some("HomeWiFi"), &home).alert());
        c.trusted_ssids = vec!["HomeWiFi".into()];
        c.trusted_subnets = vec!["192.168.1.0/24".into()];
        assert!(!app_with(c.clone(), Some("HomeWiFi"), &home).alert());
        assert!(!app_with(c.clone(), Some("HOMEWIFI"), &home).alert()); // ignore case
        assert!(app_with(c.clone(), Some("cafe"), &home).alert());
        assert!(app_with(c.clone(), Some("HomeWiFi"), &[("wlan0", "10.0.0.9")]).alert());
        assert!(app_with(c.clone(), None, &[]).alert());
        c.trusted_require_both = false;
        assert!(!app_with(c.clone(), Some("cafe"), &home).alert());
        assert!(app_with(c.clone(), Some("cafe"), &[("wlan0", "10.0.0.9")]).alert());
        c.trusted_require_both = true;
        c.trusted_ssids = vec![]; // IP only
        assert!(!app_with(c.clone(), Some("anything"), &home).alert());
        // watch mode unaffected
        c.mode = "watch".into();
        assert!(!app_with(c, Some("HomeWiFi"), &home).alert());
    }
    #[test]
    fn hardware_trust() {
        let mut c = Config::default();
        c.mode = "trusted".into();
        c.trusted_ssids = vec!["HomeWiFi".into()];
        c.trusted_subnets = vec!["192.168.1.0/24".into()];
        c.trusted_hw = vec!["02-00-5E-10-00-01".into()];
        let home = [("wlan0", "192.168.1.5")];
        let mut a = app_with(c.clone(), Some("HomeWiFi"), &home);
        a.net.gw_mac = Some("02:00:5e:10:00:01".into());
        assert!(!a.alert(), "real router trusted");
        a.net.gw_mac = Some("de:ad:be:ef:00:01".into());
        assert!(a.alert(), "evil twin: same name + range, different router");
        a.net.bssid = Some("02:00:5e:10:00:01".into());
        assert!(!a.alert(), "matching AP BSSID also counts");
        a.net.bssid = None;
        a.config.trusted_require_both = false;
        assert!(!a.alert(), "any-one mode: name alone is enough");
    }
    #[test]
    fn mac_normalize() {
        assert_eq!(normalize_mac("02-00-5E-10-00-01").as_deref(), Some("02:00:5e:10:00:01"));
        assert_eq!(normalize_mac(" 02:00:5e:10:00:02 ").as_deref(), Some("02:00:5e:10:00:02"));
        assert!(normalize_mac("192.168.1.1").is_none());
        assert!(normalize_mac("02:00:5e:10:00").is_none());
    }
    #[test]
    fn old_config_still_loads() {
        let c: Config = toml::from_str("danger_ssids = [\"x\"]\npoll_seconds = 5\n").unwrap();
        assert_eq!(c.mode, "watch");
        assert!(c.trusted_require_both);
    }
    #[test]
    fn first_run_and_layout_defaults() {
        let fresh: Config = toml::from_str(DEFAULT_CONFIG).unwrap();
        assert!(!fresh.setup_done, "a new install shows the setup screen");
        assert_eq!(fresh.ui, "new");
        let old: Config = toml::from_str("mode = \"trusted\"\n").unwrap();
        assert!(old.setup_done, "existing configs skip the setup screen");
        assert_eq!(old.ui, "new");
        let classic: Config = toml::from_str("ui = \"classic\"\n").unwrap();
        assert_eq!(classic.ui, "classic");
    }
    #[test]
    fn rule_editing() {
        let mut c = Config::default();
        c.mode = "trusted".into();
        assert_eq!(add_rule(&mut c, Field::Names, "HomeWiFi"), Ok(true));
        assert_eq!(add_rule(&mut c, Field::Names, "homewifi"), Ok(false), "ignore case: duplicate");
        assert!(add_rule(&mut c, Field::Ranges, "10.0.0.0/33").is_err());
        assert_eq!(add_rule(&mut c, Field::Ranges, "192.168.1.0/24"), Ok(true));
        assert!(add_rule(&mut c, Field::Routers, "nope").is_err());
        assert_eq!(add_rule(&mut c, Field::Routers, "02-00-5E-10-00-01"), Ok(true));
        assert_eq!(add_rule(&mut c, Field::Routers, "02:00:5e:10:00:01"), Ok(false));
        assert_eq!(c.trusted_ssids, vec!["HomeWiFi"]);
        assert_eq!(c.trusted_hw, vec!["02:00:5e:10:00:01"]);
        assert_eq!(c.danger_ssids, vec!["dangerzone"], "watch lists untouched in trusted mode");
        c.mode = "watch".into();
        assert_eq!(add_rule(&mut c, Field::Names, "lab"), Ok(true));
        assert_eq!(c.danger_ssids, vec!["dangerzone", "lab"]);
    }
    #[test]
    fn quiet_and_switch() {
        let mut c = Config::default();
        c.mode = "trusted".into();
        c.trusted_ssids = vec!["HomeWiFi".into()];
        let mut a = app_with(c, Some("CoffeeShop"), &[("wlan0", "10.0.0.37")]);
        assert!(a.alert() && !a.quieted());
        a.quiet = Some((a.net_key(), chrono::Local::now() + chrono::Duration::hours(1)));
        assert!(a.quieted());
        a.net.addrs = vec![("wlan0".into(), "10.0.0.38".parse().unwrap())];
        assert!(!a.quieted(), "quiet ends when the network changes");
        let net = |name: &str, active, in_range| SavedNet {
            name: name.into(),
            uuid: name.into(),
            ssid: name.into(),
            active,
            in_range,
            signal: in_range.then_some(60),
        };
        a.saved = vec![net("CoffeeShop", true, true), net("Guest", false, true), net("HomeWiFi", false, true)];
        assert_eq!(a.switch_candidate(), Some(2), "only a trusted network in range is offered");
        a.saved[2].in_range = false;
        assert_eq!(a.switch_candidate(), None);
    }
    #[test]
    fn nm() {
        assert_eq!(nm_fields(r"yes:my\:net"), vec!["yes", "my:net"]);
    }
}

#[cfg(test)]
mod live {
    #[test]
    #[ignore] // talks to NetworkManager: cargo test -- --ignored --nocapture
    fn list_saved() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        for n in rt.block_on(super::load_saved_networks()) {
            println!("LABEL: {}", n.label());
        }
    }
}

#[cfg(test)]
mod live_probe {
    #[test]
    #[ignore] // talks to the real network stack: cargo test -- --ignored --nocapture
    fn probe_now() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let n = rt.block_on(super::probe());
        println!("PROBE ssid={:?} bssid={:?} gw={:?} gw_mac={:?} addrs={:?}", n.ssid, n.bssid, n.gw_ip, n.gw_mac, n.addrs);
    }
}
