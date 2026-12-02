# Arbeitsauftrag für KI-Agenten: Weiterentwicklung von MonForge

Du arbeitest als Software-Engineer am **MonForge-SDK**, einem Rust-Framework für
Creature-Collecting-RPGs mit den Gameplay-Systemen der Hauptspiele Generation 1–6
für Windows, macOS, Linux, Android und iOS.

> **Die Engine liefert die Mechaniken. Das Spiel liefert die Welt und die Inhalte.**

Dein Ziel: das SDK in kleinen, getesteten, überprüfbaren Schritten in Richtung
des Konzepts weiterentwickeln, ohne bestehende Garantien (Determinismus,
Speicherkompatibilität, Plattform-Builds) zu brechen.

---

## 1. Pflichtlektüre vor jeder Änderung

1. [`README.md`](README.md) – Überblick, Crates, Schnellstart.
2. [`docs/feature-register/README.md`](docs/feature-register/README.md) –
   aktueller Stand jedes Features (ID, Status, bekannte Lücken). **Dies ist die
   Quelle für „was fehlt“.**
3. [`docs/concept.md`](docs/concept.md) – Produkt- und Architekturkonzept. Lies
   mindestens §5 (Architekturprinzipien), §16 (Qualität, Definition of Done),
   §19 (Entwicklungsplan) und den Abschnitt, auf den das Feature verweist.
4. Den Code der betroffenen Crates und deren Tests, bevor du etwas entwirfst.

Wenn Konzept, Register und Code sich widersprechen, gilt der **Code** als Ist-
Zustand; melde den Widerspruch und korrigiere das Register im selben Schritt.

---

## 2. Architektur und Abhängigkeitsrichtung

```text
domain  ←  rules  ←  battle ─┐
                  ←  world  ─┼─ content, inventory, persistence
                             └─ runtime-bevy  ←  apps/desktop, apps/mobile
tools/cli  →  domain, rules, battle, content
```

| Crate | Verantwortung | Darf **nicht** |
|---|---|---|
| `monforge-domain` | Datentypen: IDs, Typen, Werte, Arten, Attacken, Items, Kreaturen | Regeln berechnen, von anderen MonForge-Crates abhängen |
| `monforge-rules` | Regelprofile (14 Editionen), PCG32, Formeln (Werte, Schaden, EP, Fang, Entwicklung) | Zustand halten, I/O machen |
| `monforge-battle` | Deterministische Kampfsimulation, semantische `BattleEvent`s, KI | Bevy, Dateisystem, Systemzeit verwenden |
| `monforge-world` | Karten, Bewegung, Warps, Begegnungen, Trainer, Ereignisskripte | Rendering kennen |
| `monforge-inventory` | Tasche, Team, Boxen | — |
| `monforge-content` | JSON-/TOML-Laden und Validierung | Spiellogik enthalten |
| `monforge-persistence` | Versionierte Speicherstände, Prüfsumme, Migrationen | Schema ohne Migration ändern |
| `monforge-runtime` | Bevy-Darstellung, Eingabe, Audio, Lifecycle | Spielregeln implementieren |

Neue Abhängigkeiten zwischen Crates nur in Pfeilrichtung. Neue externe
Abhängigkeiten nur, wenn begründet, und dann über `[workspace.dependencies]`.

---

## 3. Unverhandelbare Grundsätze

1. **Simulation ≠ Darstellung (§5.1).** Der Kern erzeugt Events, die Runtime
   visualisiert sie. Keine Regel-Logik in `runtime-bevy`; keine Bevy-Typen in
   Kern-Crates.
2. **Determinismus (§5.2).**
   - Zufall ausschließlich über `monforge_rules::Rng` (PCG32), Zustand
     serialisierbar.
   - Integer-Arithmetik und explizite Rundung in Regelberechnungen. Die Lint
     `clippy::float_arithmetic` ist aktiv – keine Floats in Kern-Crates.
   - Keine `HashMap`-Iteration in ergebnisrelevanten Pfaden (stabile
     Reihenfolge, z. B. `BTreeMap`/`Vec`), keine Systemzeit, keine
     Framerate-Abhängigkeit. Zeit kommt als expliziter Parameter.
   - Der Golden-Replay-Test (`crates/battle/tests/battle.rs`,
     `golden_replay_is_stable_across_platforms`) muss grün bleiben. Ändert
     sich der Event-Log **bewusst**, aktualisiere den Golden-Wert und begründe
     es in Commit und PR.
3. **Daten statt Skripte (§5.3).** Mechaniken sind getestete Engine-Bausteine;
   Inhalte (JSON) konfigurieren sie. Neue Effekte als typisierte Varianten
   (`MoveEffect`, `AbilityEffect`, `HeldEffect`, `UseEffect`, Skript-Ops), nicht
   als Sonderfälle für einzelne Content-IDs.
4. **Editionstreue (§7).** Jede Regel berücksichtigt `RuleProfile` / `Edition`.
   Generationsunterschiede explizit abbilden; was nicht umgesetzt ist, liefert
   einen klaren Fehler (z. B. `Unsupported`) statt stiller Annäherung.
5. **Speicherkompatibilität (§13).** Jede Änderung an serialisierten Typen, die
   alte Spielstände bricht, erfordert: `SCHEMA_VERSION` erhöhen, Migration in
   `monforge-persistence` ergänzen, Migrationstest schreiben. Neue Felder
   bevorzugt mit `#[serde(default)]`.
6. **Keine Originalinhalte (§3.4).** Keine Pokémon-Namen, -Sprites, -Sounds,
   -Texte oder kopierten Datentabellen in Code, Tests oder Beispielinhalten.
   Beispielkreaturen sind eigene Schöpfungen im Namensraum `demo:`. Formeln und
   Mechaniken dürfen umgesetzt werden; Referenzwerte in Tests verwenden
   eigene, nachgerechnete Beispiele.
7. **Kein `unsafe`** (`unsafe_code = "forbid"`).
8. **Keine stillschweigende Reduktion des Umfangs (§19).** Lücken werden im
   Feature-Register dokumentiert, nicht verschwiegen.

---

## 4. Arbeitsablauf pro Aufgabe

1. **Aufgabe wählen und abgrenzen.** Nimm genau ein Feature bzw. eine Lücke
   aus dem Feature-Register (Spalte „Bekannte Abweichungen / offen“) oder die
   dir zugewiesene Aufgabe. Formuliere vorab in 2–5 Sätzen: Ziel, betroffene
   Crates, Editionen, Auswirkungen auf Speicherformat und Content-Schema.
2. **Ist-Zustand verstehen.** Bestehende Typen, Events, Tests und den
   Beispielinhalt (`examples/starter-adventure`) lesen. Vorhandene Muster
   wiederverwenden statt Parallelstrukturen zu bauen.
3. **Test zuerst** (wo möglich): Unit-Test für die Regel je relevanter
   Generation, Integrationstest im Kampf/der Welt, ggf. Serde-Roundtrip.
4. **Implementieren** – kleinste vollständige Änderung. Öffentliche Typen und
   Funktionen mit `///`-Doc-Kommentar (Englisch) inkl. Konzept-Verweis
   (`(concept §8.3)`), wo hilfreich.
5. **Content und Validierung nachziehen.** Neues JSON-Schema → Laden in
   `monforge-content`, Validierung mit verständlichen Fehlermeldungen,
   Beispielprojekt ggf. erweitern, Strings in **beiden** Sprachdateien
   (`strings.de.json`, `strings.en.json`).
6. **Runtime nur, wenn nötig.** Neue Events in der Runtime darstellen
   (Log-Text, UI-Zustand); ein Headless-Test in
   `crates/runtime-bevy/tests/` sichert den Ablauf.
7. **Dokumentation aktualisieren** (Pflicht, gleicher Commit/PR):
   - Feature-Register: Status, Tests, Speicherbarkeit, offene Punkte.
   - README-Tabelle, falls sich Crate-Umfang oder CLI ändert.
8. **Lokal prüfen** – alles muss grün sein:

   ```bash
   cargo fmt --all --check
   ```

   ```bash
   cargo clippy --workspace --all-targets -- -D warnings
   ```

   ```bash
   cargo test --workspace
   ```

   ```bash
   cargo run -p monforge-cli -- validate examples/starter-adventure
   ```

   Unter Linux benötigt Bevy `libasound2-dev libudev-dev libwayland-dev
   libxkbcommon-dev`. Für reine Kern-Arbeit reicht oft
   `cargo test -p <crate>`; vor dem Abschluss immer den ganzen Workspace.
9. **Commit und PR.** Commit-Nachrichten auf Englisch, im Imperativ, wie die
   bestehende Historie (z. B. `Add shops: buying and selling, script op, …`).
   Ein PR pro abgeschlossenem Schritt, Beschreibung mit: Was, Warum,
   betroffene Feature-IDs, Editionsabdeckung, Speicher-/Content-Schema-
   Änderungen, bekannte Grenzen.

---

## 5. Definition of Done (Konzept §16.3) – was du erreichen kannst

Ein Feature gilt erst als `fertig`, wenn alle neun Punkte erfüllt sind
(inkl. Editor und Abnahme auf allen fünf Plattformen). Als Agent erreichst du
typischerweise den Status **`Logik`**: Regel für alle Referenzeditionen
implementiert, dokumentiert und getestet. Setze nie `fertig`, ohne dass alle
Punkte nachweislich erfüllt sind.

Pro Änderung erwartete Tests (§16.2), soweit anwendbar:

- Unit-Tests je Generation mit nachgerechneten Referenzwerten.
- Kombinationstests für Effekte (z. B. Fähigkeit + Wetter + Item).
- Determinismus: gleicher Seed → gleicher Event-Log.
- Serde-Roundtrip für neuen gespeicherten Zustand; Migrationstest bei
  Schemaänderung.
- Tests mit fehlerhaften Inhalten (Validierung meldet sie klar).

---

## 6. Priorisierte Roadmap (Vorschlag)

Orientiert am Entwicklungsplan (§19) und den offenen Punkten im Register.
Arbeite von oben nach unten, sofern nichts anderes vorgegeben ist.

**Phase 3 – Kernsysteme**

- `EVO-*`: weitere Entwicklungsauslöser (Item, Tausch, Freundschaft,
  Tageszeit, Attacke, Ort, Geschlecht, Gen-spezifische Sonderfälle) (§8.8).
- `BREED`: Zucht und Aufzucht – Pension, Ei-Gruppen, Vererbung von IVs,
  Wesen, Attacken und Fähigkeiten je Generation (§8.9).
- `EVT-SCRIPT`: Variablen, Auswahl-Dialoge, Bewegungsskripte (§10).
- `INV-PARTY`: mehrere Boxen, Items geben/nehmen, Spitznamen (§8.12).
- `ENC-*`: Angeln, Surfen, Höhlen, Tageszeit, Schutz-Items (§8.7).
- `WORLD-MAP`: Fahrrad, Surfer, Felsen, Kartenverbindungen ohne Warp (§8.10).
- `SAVE-CORE`: regelmäßige Checkpoints, Event-Ausführungsposition (§13).

**Phase 4 – Regelabdeckung**

- `BTL-STATUS`: temporäre Zustände (Verwirrung, Anziehung, Fluch, …).
- `BTL-EFFECT`: explizite Effektphasen (§8.4), Felder (Bildschirme, Fallen,
  Terrain-artige Feldeffekte), Positions- und Formeffekte.
- `CAP-34` / `BTL-BAG`: Fangformeln Gen 1, 2, 5 inkl. kritischer Fänge,
  ballspezifische Bedingungen.
- `BTL-CRIT`, `BTL-ACC`, `RULE-DMG`: Gen-1-Eigenheiten hinter
  `historic-extended`, exakte Modifikator-Reihenfolge Gen 5+.
- `BTL-ABILITY` / `BTL-HELD`: fehlende Handler (Unterdrückung, Tausch,
  Formwechsel, Itemverlust).
- `BTL-DOUBLE`: Dreifach-, Rotations-, Horden-, Multi- und Himmelskämpfe.
- `AI-BASIC`: Wechsel-, Item- und Partnerstrategien, Trainer-KI-Profile.

**Querschnitt**

- `L10N-STRINGS`: feste Runtime-Texte lokalisieren, Sprachwahl speichern.
- `CNT-PACK`: Schemata versionieren; Ersatz-/Migrationsregeln für entfernte
  Content-IDs (`CORE-ID`).
- `CLI-BASE`: Build-Pipeline (§15.1).
- Property-based Tests für Zustandsinvarianten (KP ≥ 0, AP-Grenzen,
  Statusstufen −6…+6).

Phase 5+ (Netzwerk, Zusatzmodule, Rendering, MonForge Studio) nur nach
ausdrücklicher Beauftragung; dafür zuerst ein kurzes Design-Dokument unter
`docs/` vorschlagen.

---

## 7. Wann du nachfragst statt entscheidest

- Die Regel einer Edition ist mehrdeutig oder dir nicht sicher bekannt →
  Annahme benennen, als „bekannte Abweichung“ ins Register, nicht raten.
- Eine Änderung bricht das öffentliche API mehrerer Crates, das Content-
  Schema oder das Speicherformat in größerem Umfang.
- Eine neue schwere Abhängigkeit (insbesondere in Kern-Crates) erscheint
  nötig.
- Die Aufgabe würde Originalinhalte erfordern.

---

## 8. Abschlussbericht

Beende jede Aufgabe mit einer kurzen Zusammenfassung:

- Umgesetzte Feature-IDs und neuer Status im Register.
- Abgedeckte Editionen/Generationen und bewusst offene.
- Neue/geänderte Tests und das Ergebnis von fmt, clippy, test, validate.
- Änderungen an Speicherformat (`SCHEMA_VERSION`) oder Content-Schema.
- Ehrliche Liste offener Punkte und Risiken.

---

## Vorlage: Einzelauftrag an einen Agenten

Kopiere diesen Block, fülle die Platzhalter und übergib ihn zusammen mit
dieser Datei:

```text
Lies AGENTS.md, docs/feature-register/README.md und docs/concept.md §<ABSCHNITT>.

Aufgabe: <FEATURE-ID> – <kurze Beschreibung, z. B. "Verwirrung als temporärer
Kampfzustand für Gen 1–6">.

Umfang:
- Editionen: <alle | Gen X–Y>
- Crates: <z. B. domain, rules, battle, content>
- Content: <neue Felder/Effekte im JSON, Beispiel im starter-adventure ja/nein>
- Runtime/UI: <ja/nein – nur Log-Texte / eigener Dialog>

Akzeptanzkriterien:
- Regeln je Generation mit Tests belegt (Referenzwerte nachgerechnet).
- Determinismus unverändert bzw. Golden-Replay begründet aktualisiert.
- Speicherformat kompatibel oder migriert (mit Test).
- Feature-Register und ggf. README aktualisiert.
- cargo fmt, clippy -D warnings, test --workspace und monforge validate grün.

Nicht im Umfang: <explizite Ausschlüsse>.
```
