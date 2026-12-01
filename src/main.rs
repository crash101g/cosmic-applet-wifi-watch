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

# Settings popup size (logical pixels, i.e. after display scaling).
# The layout fits without scrolling at 1080p/150%; a scroll bar appears only if needed.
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
            Config::default()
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
        run("nmcli", &["-t", "-f", "SSID", "device", "wifi", "list", "--rescan", "no"]),
    );
    let visible: Vec<String> = visible.lines().map(|l| nm_fields(l).remove(0)).collect();
    let mut nets = Vec::new();
    for f in conns.lines().map(nm_fields) {
        if f.len() < 4 || f[2] != "802-11-wireless" {
            continue;
        }
        let ssid_out = run("nmcli", &["-g", "802-11-wireless.ssid", "connection", "show", "uuid", &f[1]]).await;
        let ssid = nm_fields(ssid_out.trim_end_matches('\n')).remove(0);
        nets.push(SavedNet {
            in_range: visible.iter().any(|v| *v == ssid),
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
}

impl App {
    fn primary(&self) -> Option<&(String, Ipv4Addr)> {
        self.net
            .addrs
            .iter()
            .find(|(i, _)| self.net.wifi_ifaces.contains(i))
            .or_else(|| self.net.addrs.first())
    }

    fn ssid_in(&self, list: &[String]) -> bool {
        let ic = self.config.ssid_ignore_case;
        self.net.ssid.as_deref().is_some_and(|s| {
            list.iter().any(|d| if ic { d.to_lowercase() == s.to_lowercase() } else { d == s })
        })
    }

    fn ssid_hit(&self) -> bool {
        self.ssid_in(&self.config.danger_ssids)
    }

    fn ip_hit(&self) -> bool {
        self.net
            .addrs
            .iter()
            .any(|(_, ip)| self.config.danger_subnets.iter().any(|r| ip_matches(*ip, r)))
    }

    fn trusted_mode(&self) -> bool {
        self.config.mode == "trusted"
    }

    /// Trusted mode: (name trusted, IP trusted, hardware trusted); None = list left empty (not checked).
    /// The IP checked is the one shown in the panel (Wi-Fi first), so e.g. a Docker
    /// bridge address doesn't count against you.
    fn trusted_parts(&self) -> (Option<bool>, Option<bool>, Option<bool>) {
        let c = &self.config;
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
        } else if self.config.trusted_require_both {
            checks.iter().all(|x| *x)
        } else {
            checks.iter().any(|x| *x)
        }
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

    fn alert(&self) -> bool {
        if self.trusted_mode() {
            !self.trusted()
        } else {
            self.ssid_hit() || self.ip_hit()
        }
    }

    /// The /24 range of the address shown in the panel, e.g. "192.168.1.0/24".
    fn current_range(&self) -> Option<String> {
        self.primary().map(|(_, ip)| {
            let o = ip.octets();
            format!("{}.{}.{}.0/24", o[0], o[1], o[2])
        })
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
        format!("⚠ ALERT: {}", why.join(", "))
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

    fn popup_view(&self) -> Element<'_, Message> {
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
        let app = App {
            core,
            draft: Draft::from_config(&config),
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
        };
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
        if self.alert() && self.config.blink {
            let blink = time::every(Duration::from_millis(self.config.blink_ms.max(100))).map(|_| Message::Blink);
            Subscription::batch([poll, events, blink])
        } else {
            Subscription::batch([poll, events])
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let alert_lit = self.alert() && (!self.config.blink || self.blink_on);
        let label = self.core.applet.text(self.label());

        let inner: Element<Message> = if alert_lit {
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
        App {
            core: Core::default(),
            draft: Draft::from_config(&cfg),
            config: cfg,
            net: NetState {
                ssid: ssid.map(String::from),
                addrs: ips.iter().map(|(i, a)| (i.to_string(), a.parse().unwrap())).collect(),
                wifi_ifaces: vec!["wlan0".into()],
                ..Default::default()
            },
            blink_on: true,
            popup: None,
            notice: None,
            confirm_exit: false,
            saved: vec![],
            saved_labels: vec![],
            selected_net: None,
            connecting: None,
            last_logged: None,
        }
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
