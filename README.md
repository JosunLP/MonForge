# MonForge

Rust-Framework für Creature-Collecting-RPGs mit den Gameplay-Systemen der
Hauptspiele aus Generation 1–6 – für Windows, macOS, Linux, Android und iOS.

> **Die Engine liefert die Mechaniken. Das Spiel liefert die Welt und die Inhalte.**

Das vollständige Produkt- und Architekturkonzept steht in
[`docs/concept.md`](docs/concept.md), der aktuelle Umsetzungsstand je Feature im
[Feature-Register](docs/feature-register/README.md).

## Status

Frühe Entwicklung: Kern (Phase 0–2) und Plattformprototyp (Phase 1).

| Crate | Inhalt |
|---|---|
| [`monforge-domain`](crates/domain) | Content-IDs, Typen, Werte, Wesen; Arten, Attacken, Fähigkeiten, Items, Wetter; Kreatur-Instanzen |
| [`monforge-rules`](crates/rules) | Regelprofile für 14 Editionen, PCG32-Zufall, Typentabellen (Gen 1 / 2–5 / 6), Werteberechnung, Schadensformeln, Wachstumskurven, Fang, Level-Entwicklung |
| [`monforge-battle`](crates/battle) | Deterministischer Einzel- und Doppelkampf mit semantischen Events: Positionen und Flächenattacken, Status, Statusstufen, Wetter, Fähigkeiten, getragene Items, Taschen-Items und Fang, EP/Levelaufstieg, KI |
| [`monforge-content`](crates/content) | Laden und Validieren von JSON-Inhalten und `monforge.toml` |
| [`monforge-world`](crates/world) | Kachelkarten, Bewegung, Warps, wilde Begegnungen, Trainer mit Sichtlinie, Ereignisskripte mit Flags |
| [`monforge-inventory`](crates/inventory) | Tasche mit Fächern, Items außerhalb des Kampfes, Team-Reihenfolge und Boxen |
| [`monforge-breeding`](crates/breeding) | Pension, Zuchtkompatibilität, Ei-Erzeugung mit Vererbung je Generation, Ei-Zyklen und Schlüpfen |
| [`monforge-persistence`](crates/persistence) | Versionierte Speicherstände mit Prüfsumme, atomarem Schreiben, Backup und Migrationen |
| [`monforge-runtime`](crates/runtime-bevy) | Bevy-0.20-Runtime: Overworld mit Dialogen, Kampf-UI, Touch/Maus/Tastatur/Gamepad, prozedurales Audio, Autosave, Lifecycle (Hintergrund/Fortsetzen) |
| [`monforge-desktop`](apps/desktop) | `monforge-play` für Windows, macOS, Linux |
| [`monforge-mobile`](apps/mobile) | Einstiegspunkt für Android (`.so`) und iOS (`.a`) |
| [`monforge-cli`](tools/cli) | `monforge profiles`, `validate`, `new`, `battle`, `build` |

Das Beispielprojekt ist als spielbarer Vertical Slice angelegt: Zuhause,
Stadt, Labor und Route mit Startkreatur, wilden Begegnungen, zwei Trainern,
Holquest, Fang, Entwicklung und Speichern/Fortsetzen.

Inhalte sind lokalisierbar (`strings.de.json`, `strings.en.json`); fehlende
Übersetzungen meldet `monforge validate`.

Noch **nicht** vorhanden: Zucht, Sprite- und 3D-Rendering, MonForge Studio, Server/Multiplayer sowie APK-/Xcode-Paketierung
und Gerätetests für Android und iOS. Siehe Entwicklungsplan in Konzept §19 und
das Feature-Register.

## Grundsätze

- **Simulation ≠ Darstellung:** Der Kern erzeugt Events, die Runtime visualisiert sie.
- **Determinismus:** feste Zufallsquelle, Integer-Arithmetik, explizite Rundung.
  Ein Golden-Replay-Test prüft bitgleiche Ergebnisse auf x86-64 und ARM64.
- **Daten statt Skripte:** Inhalte konfigurieren getestete Engine-Mechaniken.
- **Keine Originalinhalte:** Das Beispiel nutzt ausschließlich eigene Kreaturen.

## Schnellstart

Unter Linux braucht Bevy zusätzlich `libasound2-dev`, `libudev-dev`,
`libwayland-dev` und `libxkbcommon-dev`.

```bash
cargo test --workspace
```

```bash
cargo run -p monforge-desktop --release
```

Optionen: `monforge-play [PROJEKTORDNER] [--save DATEI] [--fresh] [--fast]`.
Steuerung: Pfeiltasten/WASD, Steuerkreuz oder Stick bzw. das Touch-Steuerkreuz
zum Laufen; Enter/Leertaste/Z bzw. Gamepad-A zum Sprechen und Bestätigen.
Ohne Projektordner startet das eingebettete Beispielprojekt.

```bash
cargo run -p monforge-cli -- validate examples/starter-adventure
```

```bash
cargo run -p monforge-cli -- battle examples/starter-adventure --a demo:emberkit --b demo:sproutle --level 18 --seed 7
```

```bash
cargo run -p monforge-cli -- battle examples/starter-adventure --double --a demo:pebblin,demo:blazefang,demo:dustmite --b demo:rippleon,demo:sparkwing,demo:lumoth --level 30
```

```bash
cargo run -p monforge-cli -- new my-game --profile gen6-oras
```

Build-Pipeline (Konzept §15.1): prüft Konfiguration und Inhalte, packt das
Projekt mit Prüfsummen, kompiliert den Desktop-Player und schreibt
`build-report.json`. Schritte, die eine externe Umgebung brauchen
(Signieren, Xcode, Android-SDK), werden als `external` mit dem nötigen
Befehl ausgewiesen.

```bash
cargo run -p monforge-cli -- build examples/starter-adventure --out dist
```

Regelprofile: `gen1-rb`, `gen1-y`, `gen2-gs`, `gen2-c`, `gen3-rs`, `gen3-e`,
`gen3-frlg`, `gen4-dp`, `gen4-pt`, `gen4-hgss`, `gen5-bw`, `gen5-b2w2`,
`gen6-xy`, `gen6-oras`.

## Rechtliches

MonForge enthält keine Pokémon-Assets, Markenbestandteile oder kopierten
Originalinhalte. Die Nutzung des Frameworks verleiht keine Rechte an
Pokémon-Inhalten; auch kostenlose Fanprojekte benötigen eine gesonderte
rechtliche Bewertung. Pokémon ist eine Marke von Nintendo, Creatures Inc. und
GAME FREAK inc.; MonForge steht in keiner Verbindung zu diesen Unternehmen.

Lizenz: [MIT](LICENSE). Die eingebettete Schrift JetBrains Mono steht unter
der Apache-2.0-Lizenz (`crates/runtime-bevy/assets/fonts`).
