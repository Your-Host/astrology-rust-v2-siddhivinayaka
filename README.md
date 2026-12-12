# Vortex2 — Vedic Astrology Suite (Rust)

A high-accuracy, high-performance Rust port of the Vedic astrology suite.
The engine uses **Swiss Ephemeris DE431** through the `sweph` crate and serves
the existing web UI from an `axum` HTTP server.

This repository contains the **Rust build only**. The Python/Flask backend and
the Milan / numerology modules are intentionally not included.

## Features

- D1–D60 divisional charts, Chalit, Varshphal, Karakamsa, Swamsa,
  Ashtakvarga chart and North/South Indian layouts
- Panchanga, sunrise/sunset, muhurta, avkahada, ghatak chakra
- Planetary positions, nakshatra/pada, retrogradation and combustion
- Shadbala and Bhavabala
- Ashtakvarga (BAV/SAV/Prastara)
- Aspects, house systems, KP cusps, KP significators and ruling planets
- Vimshottari (deep), Yogini, Char and Lal Kitab dashas
- Jaimini, Arudha, Argala, Sudarshana, Sade Sati, Gochara
- Yogas and Ishta Devata
- DOB-only mode: proves which values stay fixed across a whole birth day
- Saved profiles (`profiles.json`), markdown report download/export

## Requirements

- Rust stable (1.75+)
- A C toolchain for the vendored Swiss Ephemeris C sources:
  - Windows: MSVC Build Tools
  - Linux: `build-essential` / `gcc` or `clang`
  - macOS: Xcode Command Line Tools
- `vortex2/ephe/sepl_18.se1` and `vortex2/ephe/semo_18.se1` (included)

## Build and run

```bash
cd vortex2
cargo build --release
./target/release/vortex2          # Windows: .\target\release\vortex2.exe
```

Open <http://127.0.0.1:5000>.

The server resolves its web root to the repository root (the parent of
`vortex2/`), where `templates/`, `static/`, `profiles.json` and `vortex2/ephe/`
live. If you move the project after building, rebuild or set `VORTEX2_BASE`.

### Configuration

| Variable | Default | Meaning |
| --- | --- | --- |
| `VORTEX2_BIND` | `127.0.0.1:5000` | Bind address. Use `0.0.0.0:5000` for LAN access |
| `VORTEX2_BASE` | project root | Folder containing `templates/`, `static/`, `profiles.json` |

```bash
VORTEX2_BIND=0.0.0.0:5000 ./target/release/vortex2
```

## API

| Method | Path | Purpose |
| --- | --- | --- |
| `GET` | `/` | Web UI |
| `GET` | `/api/profiles` | List profiles |
| `POST` | `/api/profiles` | Create or update a profile |
| `DELETE` | `/api/profiles/:id` | Delete a profile |
| `POST` | `/api/calculate` | Full horoscope for supplied birth data |
| `GET` | `/api/calculate/default` | Horoscope for the default profile |
| `POST` | `/api/calculate/dob-only` | Whole-day proof when birth time is unknown |
| `GET` | `/api/profiles/:id/chart` | Profile horoscope |
| `GET` | `/api/profiles/:id/yogas` | Yogas and Ishta Devata |
| `GET` | `/api/profiles/:id/report.md` | Markdown report download |
| `POST` | `/api/export/markdown` | Write markdown reports into a folder |

## Accuracy notes

- Positions come from Swiss Ephemeris DE431 and were validated against the
  original engine to arcsecond level.
- The displayed mean Lahiri ayanamsa and true obliquity use the same mean
  formulae as the original engine; positions use the true (nutated) values.
- Remaining sub-second / ~1 arcsecond differences against the Python reference
  are due to the different ephemeris file and are expected.

## Android

See the companion Termux repository
`astrology-termux-v2-siddhivinayaka`, or run `termux android version/install-and-run.sh`
from this project on a phone.

## Data and privacy

`profiles.json` holds saved birth details. Keep this repository private and
back up the file if you add charts you want to keep.
