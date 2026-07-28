<div align="center">

![Logo](images/OpenFreeManager.png)

[![License: GPL v3](https://img.shields.io/badge/License-GPLv3-blue.svg)](https://www.gnu.org/licenses/gpl-3.0)
[![Rust](https://shields.io/badge/-Rust-FF4500?style=flat&logo=rust)](https://www.rust-lang.org/)
[![Tauri](https://shields.io/badge/-Tauri-2E8B57?style=flat&logo=tauri)](https://tauri.app/)
[![React](https://shields.io/badge/-React-1434A4?style=flat&logo=react)](https://react.dev/)

**A free and open source football management simulation game**

[Features](#features) • [Screenshots](#screenshots) • [Installation](#installation--development) • [Credits](#credits--attribution) • [License](#license)

</div>

---

**FreeManangerGreen** (working title: *Projeto Onze*) is a free, open source, non-commercial football/soccer manager game, licensed under [GPLv3](LICENSE.md), inspired by the famous franchise Football Manager&trade;.

This project started as a fork of [OpenFootManager](https://github.com/openfootmanager/openfootmanager) and has since diverged with its own roadmap and feature set — see [Credits & Attribution](#credits--attribution) for the full story and required license notices. It is developed and maintained independently here; it has no organizational affiliation with the upstream OpenFootManager project.

## FEATURES

- **Text-based match simulation** with event-driven commentary and score progression, playable live, as a spectator, or instantly resolved.
- **Full squad management** for roles, depth planning, and player development decisions.
- **National team management** — federation call-ups, squad selection, and live international fixtures alongside your club job.
- **World Cup, Eurocopa, and Copa América** — real confederation-based qualifying, group-and-knockout finals, host bidding, and a persistent Hall of Fame of champions and top scorers.
- **Transfer and contract workflows** to buy, sell, and negotiate player moves.
- **Training and staff systems** to improve performance through coaching and planning.
- **Dynamic inbox and news generation** that keeps you updated on club and world events.
- **Scouting support** for discovering talent and evaluating future signings.
- **Hall of Fame** — club, individual, manager, and national-team records derived from the world's real simulated history.
- **Persistent game data** backed by SQLite for local saves and progression.
- **Modern desktop app experience** built with Tauri + React for speed and low overhead.
- **Multi-language support** with i18n foundations across 11 locales.
- **Free, open source, and non-commercial** under GPLv3.

## SCREENSHOTS

Click any image to open the full-size version.

<a href="images/screenshots/inbox.png"><img src="images/screenshots/inbox.png" alt="Inbox screen" width="220" /></a>
<a href="images/screenshots/news.png"><img src="images/screenshots/news.png" alt="News screen" width="220" /></a>
<a href="images/screenshots/manage_squad.png"><img src="images/screenshots/manage_squad.png" alt="Manage squad screen" width="220" /></a>

<a href="images/screenshots/matchlive.png"><img src="images/screenshots/matchlive.png" alt="Match live screen" width="220" /></a>
<a href="images/screenshots/training.png"><img src="images/screenshots/training.png" alt="Training screen" width="220" /></a>
<a href="images/screenshots/playertalk.png"><img src="images/screenshots/playertalk.png" alt="Player talk screen" width="220" /></a>

<a href="images/screenshots/presstalk.png"><img src="images/screenshots/presstalk.png" alt="Press talk screen" width="220" /></a>

## ARCHITECTURE

Built using modern web technologies:

- **Rust**: backend for the match simulation engine and game state.
- **Tauri**: lightweight desktop application shell.
- **React + TypeScript + TailwindCSS**: the frontend interface.
- **SQLite**: local persistence for game saves.

Architecture decisions and the project's own roadmap live under [`docs/onze/`](docs/onze/), including the ADRs that record why this project forked OpenFootManager and how it's evolved since.

## INSTALLATION & DEVELOPMENT

The game is still in early active development. To build and run the debug version, you need to install standard tools for Rust, Node, and Tauri development:

1. Install **Rust** (via `rustup`)
2. Install **Node.js** (v18+)
3. Install Tauri dependencies for your specific OS (see the [Tauri Prerequisites Guide](https://v2.tauri.app/start/prerequisites/))

Clone the repository and install dependencies:

```bash
git clone https://github.com/allcantarra/FreeManangerGreen.git
cd FreeManangerGreen
npm install
```

Run the development desktop app:

```bash
npm run tauri dev
```

Run tests:

```bash
npm test
cd src-tauri
cargo test --workspace
```

## CREDITS & ATTRIBUTION

This project began as a fork of **[OpenFootManager](https://github.com/openfootmanager/openfootmanager)**, copyright (C) 2020-2026 Pedrenrique G. Guimarães, itself licensed under GPLv3. The match simulation engine, core season loop, and original UI foundations trace back to that project. Full credit and thanks to its author and contributors — this project would not exist without that head start.

This repository is developed independently going forward, with its own roadmap, features, and codebase changes, and carries no organizational link to the upstream project. As required by GPLv3, the original copyright notice is preserved below and in [LICENSE.md](LICENSE.md); this project's own modifications remain licensed under the same terms.

## LICENSE

    FreeManangerGreen — a free and open source soccer management game
    Forked from Openfoot Manager, Copyright (C) 2020-2026 Pedrenrique G. Guimarães
    Modifications Copyright (C) 2026 the FreeManangerGreen contributors

    This program is free software: you can redistribute it and/or modify
    it under the terms of the GNU General Public License as published by
    the Free Software Foundation, either version 3 of the License, or
    (at your option) any later version.
    This program is distributed in the hope that it will be useful,
    but WITHOUT ANY WARRANTY; without even the implied warranty of
    MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
    GNU General Public License for more details.

    You should have received a copy of the GNU General Public License
    along with this program.  If not, see <http://www.gnu.org/licenses/>.

Check [LICENSE.md](LICENSE.md) for the full license text.
