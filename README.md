# RustFin

**English** · [Français](README.fr.md)

A local-first desktop app to track a French family's net worth, one month at a time. Once a month, type in each
account's month-end balance: current accounts, Livret A / LDDS / LEP, PEA, assurance-vie, PEE / PERCOL, property and
home loans. RustFin turns that into net worth, what moved, and who holds what.

**It never connects to your bank**: no banking login, no aggregator, no server, no telemetry. Your data stays in one
file on your computer ([why this matters](#why-rustfin-never-connects-to-your-bank)).

![RustFin dashboard (demo family)](docs/screenshots/dashboard-light.png)

> The interface is in **French only** and amounts are in euros: the app is built around the French savings
> products and their regulated ceilings.

## Why RustFin never connects to your bank

Most net-worth apps ask for your online-banking login, or for an open-banking (DSP2/PSD2) consent through an
aggregator, so they can pull your accounts automatically. RustFin deliberately does not. You read each balance off
your banking app and type it in, once a month. That costs about ten minutes a month and removes a whole class of
risks.

**No bank credentials, anywhere**
- You never type your banking password, card details or 2FA codes into RustFin, so there is nothing to phish, store,
  leak or reuse.
- No third-party aggregator holds a standing permission on your accounts, and there is no consent to renew every
  few months.
- RustFin cannot move money. There is no token or API session that could start a transfer or a payment, even if the
  app or your computer were compromised.

**Far less data to lose**
- RustFin only stores **one number per account per month**. It never stores transactions: what you buy, where, from
  whom, your salary slips, health spending or donations stay out of it.
- Even if your data file leaked, it would show balances, not your life. This follows the GDPR principle of *data
  minimisation*: the safest data is data that was never collected.
- No IBANs, account numbers or bank customer IDs are needed. An account is just a name you choose ("Livret A
  Claire") and the institution's name.

**No server, no company in the middle**
- There is no RustFin account, cloud or backend, and no telemetry, analytics, ads or tracking. There is no database
  of users to breach, sell or subpoena, because there are no users on a server.
- Your data is one SQLite file on your disk. It is an open format: you can open it with any SQLite tool, export it
  to CSV, and back it up wherever you like.
- If the project stopped tomorrow, the app would keep working offline, indefinitely, with all your history.

**Nothing to break**
- There is no bank scraping or API that breaks when your bank redesigns its website, and no "re-sync failed"
  errors or missing months.
- It works with **any** institution, including those aggregators often don't support: employee-savings platforms
  (PEE / PERCOL), small insurers, foreign accounts, crypto, a property estimate.

**A small attack surface**
- The interface runs under a strict Content-Security-Policy: it can't load remote scripts or contact any website.
- The app makes exactly two network calls, and only when you ask:

| When | Where to | What is sent |
|---|---|---|
| You click *Mettre à jour depuis l'INSEE* in *Paramètres › Inflation* | INSEE's public statistics API | Nothing about you: a plain download of the public price index |
| You turn on *Paramètres › Cloud* (off by default) | **Your own** Cloudflare R2 bucket | Your data file, to a bucket only you hold the keys to |

Everything else stays on your computer. The trade-off is intentional: typing your balances once a month is also the
moment you actually look at them.

## Features

- **Monthly entry in minutes**: each month starts from last month's balances, so you change only what moved, with
  warnings for unusual jumps.
- **Dashboard**: net worth and its trend, monthly and year-to-date change, allocation by asset class, who holds
  what, remaining debt, and amounts corrected for inflation (INSEE CPI).
- **French savings products**: Livret A, LDDS, LEP, PEL, CEL, PEA (fill measured against deposits), assurance-vie
  and PEE / PERCOL with several funds, joint accounts.
- **Investments**: deposits vs gains, and a 12-month projection.
- **Property and loans**: valuations over time, amortisation schedules, outstanding capital, equity, total cost of
  each loan.
- **Private**: no account, no telemetry. All data lives in a single SQLite file on your computer.
- **Optional sync** to *your own* Cloudflare R2 bucket for several devices. It is off by default, and changes made on
  two devices are merged row by row.
- Light and dark themes, a guided first-run setup, and a demo family to explore with.

| | |
|---|---|
| ![Monthly entry](docs/screenshots/saisie.png) | ![Accounts](docs/screenshots/comptes.png) |
| ![Net worth over time, with a 12-month projection](docs/screenshots/dashboard-charts.png) | ![Monthly changes per account](docs/screenshots/dashboard-heatmap.png) |
| ![Property and loans](docs/screenshots/immobilier.png) | ![Dark theme](docs/screenshots/dashboard-dark.png) |

## Download

Get the latest build from **[Releases](https://github.com/NacoVonRufus/rustfin/releases/latest)**:

| System | File |
|---|---|
| Debian / Ubuntu | `RustFin_x.y.z_amd64.deb`, then `sudo apt install ./RustFin_x.y.z_amd64.deb` |
| Fedora / openSUSE | `RustFin-x.y.z-1.x86_64.rpm` |
| Any Linux | `RustFin_x.y.z_amd64.AppImage`, then `chmod +x` and run it |
| Windows 10/11 | `RustFin_x.y.z_x64_en-US.msi` or `RustFin_x.y.z_x64-setup.exe` |

The Windows installers are not code-signed, so SmartScreen may show a warning: click **More info → Run anyway**.

## First run

A setup wizard (about 3 minutes) walks you through the family, accounts, home and loan. You can also load a
**demo family** ("Famille Martin") to look around, then delete it in **Paramètres**.

## Where your data lives

| What | Linux | Windows |
|---|---|---|
| Data | `~/.local/share/com.rustfin2.app/rustfin.sqlite` | `%APPDATA%\com.rustfin2.app\rustfin.sqlite` |
| Automatic backups | `…/com.rustfin2.app/backups/` | `…\com.rustfin2.app\backups\` |
| Copy made before a restore | `…/com.rustfin2.app/rustfin.sqlite.bak` | `…\com.rustfin2.app\rustfin.sqlite.bak` |

The exact path is shown in **Paramètres › Données**.

## Backup and restore

- **Automatic**: on every start, RustFin copies the data file to `backups/` and keeps the 10 most recent copies.
- **Export a backup** (Paramètres › Données): save a full copy anywhere you like, for example on a USB stick.
- **Restore a backup**: RustFin first checks that the file is an intact RustFin backup, so a damaged or foreign file
  is refused and your data is left alone. The data it replaces is kept as `rustfin.sqlite.bak`.
- **Export balances to CSV**: uses `;` as the separator and a decimal comma, ready for a spreadsheet.

## Optional cloud sync (Cloudflare R2)

Under **Paramètres › Cloud**, enter your R2 account endpoint (`https://<account-id>.r2.cloudflarestorage.com`), a
bucket name and an API token limited to that bucket ("Object Read & Write"). Every device that uses the same keys
shares the same data.

- Data goes only to your own bucket, never to a RustFin server.
- If the same value changed on two devices, the last one to sync wins.
- There is no login: **anyone holding the keys can read the data**.
- The keys are stored in plain text in `sync.json`, next to the data file (readable only by your user on Linux),
  and are never put inside the synced database.

## Build from source

Prerequisites: Rust (stable), Node.js 22+, and on Linux the Tauri 2 system libraries
(`libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev patchelf`).

```sh
npm install
npm run tauri dev      # development
npm run tauri build    # installers in src-tauri/target/release/bundle/
```

Tests: `npm run check`, `npm run test:money` and `cargo test` (in `src-tauri/`).

Stack: [Tauri 2](https://tauri.app) (Rust, SQLite via rusqlite) with a [SvelteKit](https://svelte.dev) / Svelte 5
front end and [ECharts](https://echarts.apache.org) for the charts.

## Known limits

- Euro only, French interface only.
- Loans follow their amortisation schedule: no early repayment and no variable rate.
- A sold property is recorded with a 0 € valuation in the month of the sale.
- A joint account is split equally between its owners.

## Disclaimer

RustFin is a personal project, provided as is. It is not financial advice, and you should keep your own backups.

## License and credits

[MIT](LICENSE) © NacoVonRufus.

- [Inter](https://rsms.me/inter/) font: SIL Open Font License ([`static/fonts/inter/OFL.txt`](static/fonts/inter/OFL.txt)).
- Consumer price index: [INSEE](https://www.insee.fr), under the Licence Ouverte / Etalab
  ([`src-tauri/src/cpi.csv`](src-tauri/src/cpi.csv)).
- [Apache ECharts](https://echarts.apache.org): Apache-2.0.
