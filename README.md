# MonForge

Rust-Framework für Creature-Collecting-RPGs mit den Gameplay-Systemen der
Hauptspiele aus Generation 1–6 – für Windows, macOS, Linux, Android und iOS.

> **Die Engine liefert die Mechaniken. Das Spiel liefert die Welt und die Inhalte.**

Das vollständige Produkt- und Architekturkonzept steht in
[`docs/concept.md`](docs/concept.md), der aktuelle Umsetzungsstand je Feature im
[Feature-Register](docs/feature-register/README.md).

## Status

Frühe Entwicklung (Phase 0 / Beginn des Kerns). Umgesetzt ist der
deterministische, engine-unabhängige **MonForge Core**:

| Crate | Inhalt |
|---|---|
| [`monforge-domain`](crates/domain) | Content-IDs, Typen, Werte, Wesen, Art-/Attackendefinitionen, Kreatur-Instanzen |
| [`monforge-rules`](crates/rules) | Regelprofile für 14 Editionen, PCG32-Zufall, Typentabellen (Gen 1 / 2–5 / 6), Werteberechnung, Schadensformeln, Wachstumskurven, Fang, Level-Entwicklung |
| [`monforge-battle`](crates/battle) | Deterministischer Einzelkampf mit semantischen Events, Status, Statusstufen, Effektbausteinen, EP/Levelaufstieg, KI |
| [`monforge-content`](crates/content) | Laden und Validieren von JSON-Inhalten und `monforge.toml` |
| [`monforge-persistence`](crates/persistence) | Versionierte Speicherstände mit Prüfsumme, atomarem Schreiben, Backup und Migrationen |
| [`monforge-cli`](tools/cli) | `monforge profiles`, `validate`, `new`, `battle` |

Noch **nicht** vorhanden: Runtime (Bevy), Rendering, Audio, UI, Overworld,
MonForge Studio, Server/Multiplayer und Plattform-Builds. Siehe Entwicklungsplan
in Konzept §19.

## Grundsätze

- **Simulation ≠ Darstellung:** Der Kern erzeugt Events, die Runtime visualisiert sie.
- **Determinismus:** feste Zufallsquelle, Integer-Arithmetik, explizite Rundung.
  Ein Golden-Replay-Test prüft bitgleiche Ergebnisse auf x86-64 und ARM64.
- **Daten statt Skripte:** Inhalte konfigurieren getestete Engine-Mechaniken.
- **Keine Originalinhalte:** Das Beispiel nutzt ausschließlich eigene Kreaturen.

## Schnellstart

```bash
cargo test --all
```

```bash
cargo run -p monforge-cli -- validate examples/starter-adventure
```

```bash
cargo run -p monforge-cli -- battle examples/starter-adventure --a demo:emberkit --b demo:sproutle --level 18 --seed 7
```

```bash
cargo run -p monforge-cli -- new my-game --profile gen6-oras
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

Lizenz: [MIT](LICENSE)
