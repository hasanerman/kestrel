# Changelog

## 0.4.0

- Scheduled speed tests: kestrel can run a speed test in the background every 1, 3, 6, 12 or 24 hours and sends the result as a notification. It skips the test while the line is busy or offline, and tells you when the result is well below your 7-day average.
- Speed view on the Health screen: daily average download and upload for the last 7 days, compared day by day and with the 7-day average. Manual speed tests are saved there too.
- The window no longer has a close button. The minimize button hides kestrel to the tray, so it leaves the taskbar like FreeDPI.

## 0.3.0

- Game servers: add Steam game servers (CS2, Dota 2) as ping targets. The list of regions comes live from Valve, so it stays correct when servers change.
- Add any IP address or host name as your own ping target.
- Ping spike detection: when your ping jumps while your router still answers fast, kestrel records the spike and tells you whether this computer or another device on your network is using the line. You get a notification when another device is the cause.
- The settings page no longer hides values behind its scrollbar.

## 0.2.0

- Hourly view: a 7-day heat map of every hour with average ping, loss and drops, the worst hours of the day and 7-day uptime.
- Traffic tab on Windows: live download and upload per app, a feed of every connection with the site name taken from DNS, TLS and HTTP, and a packet inspector that shows the first bytes of each connection. Nothing is stored or uploaded.
- Block or allow internet access for any app with one click (Windows Firewall rules in a kestrel group, removed on uninstall).
- Average download and upload rate since kestrel started, next to the live rate.
- Speed test on the Health screen using four parallel downloads from Cloudflare's speed servers.
- Sites blocked by DNS or DPI get a "How to solve" panel that explains the block, opens the site in FreeDPI when it is installed (FreeDPI 1.0.2 or newer adds it to its list and connects), links to the FreeDPI download and shows FreeDPI on GitHub.
- Blocking an app warns when Windows Firewall is off for the current network, because the rule has no effect then.
- The GitHub link is now shown at the bottom of every screen.

## 0.1.0

- Live ping, jitter and packet loss to your router, Cloudflare and Google, measured with ICMP and a TCP fallback.
- Live graph for the last 5 minutes and history for the last hour and day.
- Outage log that tells an internet provider problem apart from a Wi-Fi or router problem.
- Site checker: tests DNS, TCP and HTTPS for each site and says whether it works, is blocked by DNS or DPI, or is down. Built-in lists plus your own sites, with a copyable report.
- Tray icon that turns green, amber or red with the connection, and notifications when the internet drops and comes back.
- Automatic updates, copyable diagnostics and a link to report problems on GitHub.
- Choose how long history is kept: 7, 30 or 90 days.
- English, Turkish and Russian, light and dark theme, start with system.
