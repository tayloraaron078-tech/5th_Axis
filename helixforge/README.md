# HelixForge

Design a coil spring, see what it should do, watch it being made, and get the 3D files and the 5-axis G-code for the
Frankenprinter (tilting head B, turntable C, Klipper).

**Status: 0.1.0. The G-code has never run on the printer.** Every file is marked `DRAFT - NOT MACHINE-READY` until the
checks in [docs/MACHINE_INTEGRATION.md](docs/MACHINE_INTEGRATION.md) are done. HelixForge never talks to the printer: it only writes files.
What works and what does not: [DEVELOPMENT_STATUS.md](DEVELOPMENT_STATUS.md).

## Use it

Run `target/release/helixforge.exe`. No installer has been made. Start with `examples/FirstTest_Small.hforge` or the default spring.

1. **Design**: pick a shape, enter sizes. The model, checks and force graph follow.
2. **Engineering**: enter a force and a deflection, get springs that fit, or the reason none does.
3. **Manufacture**: settings, chosen method and why, the machine checks.
4. **Simulation**: play the G-code, read back from the written file.
5. **Calibration**: enter measured forces of a real test spring; later predictions use them.

**Generate** writes everything into one folder. Existing files of the same name are replaced.

## Command line

| Command | What it does |
|---|---|
| `helixforge-cli new a.hforge` | Write a default project |
| `helixforge-cli check a.hforge` | Calculate, plan and check |
| `helixforge-cli generate a.hforge out [stl,step,gcode]` | Write the files. No PNG: that needs the 3D view |
| `helixforge-cli compare-config printer.cfg` | Compare the built-in machine profile with a Klipper config |
| `helixforge-cli direct-test out.gcode` | One test coil printed directly, without a mandrel |
| `helixforge-cli direct-spring out.gcode [height mm]` | Spring without a mandrel: flat end turn, stem and free coil in one piece (default 152.4 mm) |
| `helixforge-cli serve` | Local server for UI development, this computer only |

## Build

Needs Rust, Node, and on Windows the MSVC build tools and WebView2.

```powershell
npm --prefix ui ci --ignore-scripts
```
```powershell
./ui/node_modules/.bin/tauri build --no-bundle
```
```powershell
cargo test --release -p helix-core
```

UI development without the desktop window: `helixforge-cli serve`, then `npm run dev` in `ui/`.

## Documents

[Architecture](docs/ARCHITECTURE.md) · [Machine integration and first run](docs/MACHINE_INTEGRATION.md) · [Kinematics](docs/KINEMATICS.md) ·
[Manufacturing strategies](docs/MANUFACTURING_STRATEGIES.md) · [Formulas](docs/ENGINEERING_FORMULAS.md) · [Testing](docs/TESTING.md) ·
[Roadmap](ROADMAP.md) · [Changelog](CHANGELOG.md) · [Status](DEVELOPMENT_STATUS.md)
