<p align="center"><img src="assets/icon.png" width="96" alt="NetHelmet icon"></p>

# NetHelmet

English | [Română](README.ro.md)

[![Downloads](https://img.shields.io/github/downloads/RaulCapelaru/NetHelmet/total?style=for-the-badge&label=Downloads&color=ffc61a)](../../releases/latest) [![Release](https://img.shields.io/github/v/release/RaulCapelaru/NetHelmet?style=for-the-badge&label=Release&color=ffc61a)](../../releases/latest) [![Stars](https://img.shields.io/github/stars/RaulCapelaru/NetHelmet?style=for-the-badge&label=Stars&color=f59e0b)](../../stargazers) [![License](https://img.shields.io/github/license/RaulCapelaru/NetHelmet?style=for-the-badge&label=License&color=8a887e)](LICENSE) [![Ko-fi](https://img.shields.io/badge/Ko--fi-Support-ff5e5b?style=for-the-badge&logo=ko-fi&logoColor=white)](https://ko-fi.com/raulcapelaru)

Free, open-source interface for the firewall already built into **Windows 10 / 11**, written in Rust. See which apps use the internet and decide for each one. One small `.exe`, no driver, no telemetry.

<p align="center"><img src="docs/en/live.png" alt="NetHelmet Live page: apps on the left, countries on the right" width="820"></p>

## Features
- **Live**: your apps, the countries they talk to and the traffic between them
- **Apps**: allow or block each app, separately for outgoing and incoming traffic
- **Rules**: allow or block a port, an IP address or a program, with ready-made rules for Minecraft servers, Remote Desktop and file sharing
- **Temporary access**: allow a blocked app for 15 minutes, 1 hour or 4 hours
- **Plain explanations**: "Talking to a game server in Germany" instead of an address and a port
- **Safety score**: a number from 0 to 100, with a button for each thing you can fix
- **Rule guard**: shows when another program adds a firewall rule and lets you undo it
- **Profiles**: Home, Public, Gaming, Streaming and Lockdown, which cuts all traffic
- **Automation**: a profile for each network, and hours when an app has no internet
- **Timeline**: what connected, what was blocked and when
- Icon next to the clock, save and restore of your rules, English and Romanian (switch in Settings)

## Screenshots
<table>
<tr><td width="50%"><img src="docs/en/apps.png" alt="Apps"><br><b>Apps</b></td><td width="50%"><img src="docs/en/rules.png" alt="Rules"><br><b>Rules</b></td></tr>
<tr><td width="50%"><img src="docs/en/rule.png" alt="Rule editor"><br><b>Rule editor</b></td><td width="50%"><img src="docs/en/guard.png" alt="Rule guard"><br><b>Rule guard</b></td></tr>
<tr><td width="50%"><img src="docs/en/auto.png" alt="Automation"><br><b>Automation</b></td><td width="50%"><img src="docs/en/time.png" alt="Timeline"><br><b>Timeline</b></td></tr>
</table>

These six use example data. To explore the same way, without changing anything, run `NetHelmet.exe --demo`.

## Download
1. Get `NetHelmet.exe` from the [latest release](../../releases/latest).
2. Open it, accept the Administrator prompt and press **Install**.

To update, open the newer file and press **Update**. Your rules are kept.

Windows SmartScreen may warn about an unsigned app: click **More info**, then **Run anyway**. You can verify the download against `SHA256SUMS.txt` from the release:

```
certutil -hashfile NetHelmet.exe SHA256
```

To remove it, open **Settings > Apps > Installed apps**. The NetHelmet rules are deleted and the firewall settings it changed are restored.

## Command line

| Command | Result |
| --- | --- |
| `NetHelmet.exe --demo` | Opens with example data, changes nothing |
| `NetHelmet.exe --install --quiet` | Installs without a window |
| `NetHelmet.exe --uninstall --quiet` | Removes without a window |

## How it works

| Part | Role |
| --- | --- |
| Window | Shows everything and sends your choices to the service |
| Service | *NetHelmet Firewall Service* applies rules through the official Windows Firewall interface, runs schedules and watches for new rules |
| Icon | Runs without Administrator rights and can only read the status |

The window and the service talk over a local channel open only to administrators and Windows, so an ordinary program cannot unblock itself. NetHelmet sends nothing online. Its data stays in `C:\Program Files\NetHelmet\data`.

## Good to know
- A block rule always wins over an allow rule. This is how Windows Firewall works.
- Rules use IP addresses, not website names.
- Blocking an app may not end a connection that is already open.
- Countries can be wrong for some addresses, and very short connections can be missing from the timeline.
- In Gaming and Streaming, a program with its own allow rule in Windows can still connect, unless it is in the NetHelmet list.
- If another security suite replaces Windows Firewall, NetHelmet rules have no effect.

## Build from source
Requires [Rust](https://rustup.rs) and the Visual Studio C++ Build Tools with the Windows SDK.

```
cargo build --release
```

The result is `target\release\nethelmet.exe`. Run the tests with `cargo test`. Some tests change the real firewall for a moment, so they run only when asked, in an Administrator terminal: `cargo test -- --ignored --test-threads 1`.

## Support
NetHelmet is free. If it helps you, you can [support it on Ko-fi](https://ko-fi.com/raulcapelaru).

## Credits
- Country data: NRO ([nro.net](https://www.nro.net)), CC BY 4.0, prepared by [ip-location-db](https://github.com/sapics/ip-location-db)
- Country names: Unicode CLDR
- Font: Barlow, [SIL Open Font License](assets/Barlow-OFL.txt)

## License
MIT, see [LICENSE](LICENSE). Windows is a trademark of Microsoft. NetHelmet is not connected with Microsoft.


Built together with [Claude](https://claude.ai).
