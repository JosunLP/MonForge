# Feature-Register

Gemäß Konzept §16.1 erhält jedes Feature eine eindeutige ID und einen
nachvollziehbaren Status. Ein Feature ist erst **fertig**, wenn alle Punkte der
Definition of Done (§16.3) erfüllt sind – inklusive Standard-UI, Editor,
Speicherung, Eingabearten und Abnahme auf allen fünf Plattformen.

**Statusstufen der Spiellogik**

| Stufe | Bedeutung |
|---|---|
| `—` | nicht begonnen |
| `teilweise` | Teile der Regel implementiert, Lücken unten dokumentiert |
| `Logik` | Regel für alle Referenzeditionen implementiert und getestet |
| `fertig` | Definition of Done vollständig erfüllt |

Der Plattformprototyp (Phase 1) existiert, ist aber noch nicht auf Android-
und iOS-Geräten abgenommen, und MonForge Studio fehlt. Deshalb erreicht
aktuell **kein** Feature den Status `fertig`.

## Kern (Phase 0–2)

| ID | Feature | Konzept | Logik | Tests | Speicherbar | Bekannte Abweichungen / offen |
|---|---|---|---|---|---|---|
| CORE-RNG | Deterministischer, serialisierbarer Zufall (PCG32) | §5.2 | Logik | Referenzsequenz, Serialisierung | ja | — |
| CORE-INVARIANTS | Invariantentests über zufällige legale Kampfverläufe aller 14 Editionen (Einzel/Doppel): KP ≤ Max., AP ≤ Max., Statusstufen −6…+6, Fallenlagen ≤ 3, keine doppelten Aktiven, Serde-Roundtrip nach jeder Runde, Determinismus je Seed | §16.2 | Logik | `tools/cli/tests/invariants.rs` | — | Eigener PCG-Generator statt Shrinking-Framework; Welt-/Inventar-Invarianten noch nicht abgedeckt |
| CORE-ID | Stabile, namensraumbasierte Content-IDs; Ersatzregeln für umbenannte/entfernte IDs (`aliases.json`: `from` → `to`), beim Laden alter Spielstände angewendet (Werte, Map-Schlüssel mit Mengenaddition, Trainer-Siegflags) | §14.3 | Logik | ja (`apply_aliases`, `broken_aliases_are_reported`, `old_saves_are_rewritten_with_content_aliases`) | ja | Entfernen ohne Ersatz (`to` fehlt) nicht unterstützt; IDs innerhalb freier Texte/Flags außer Trainerflags werden nicht umgeschrieben |
| RULE-PROFILE | Editionsbasierte Regelprofile (14 Editionen) + Kompatibilitätsmodi | §7.1, §7.2 | teilweise | ja | ja | `historic-extended` aktiviert bisher nur den Gen-1-1/256-Fehlschlag |
| RULE-TYPES | Typentabellen Gen 1 / Gen 2–5 / Gen 6 | §8.3 | Logik | ja | — | — |
| RULE-STATS | Werteberechnung DV/StatExp (Gen 1–2), IV/EV/Wesen (Gen 3+) | §8.1 | Logik | Referenzbeispiele Gen 1/2 und Gen 3 | — | Gen 1 nutzt `sp_attack` als gemeinsamen Spezial-Wert |
| RULE-DMG | Schadensformeln Gen 1–2, 3–4, 5–6 inkl. Rundung, Flächen-, Wetter-, STAB-/Anpassungs- und Endmodifikator | §8.3 | teilweise | ja | — | Gen-1-Volltreffer-Formel vereinfacht; Modifikator-Reihenfolge Gen 5+ nur für die umgesetzten Items/Fähigkeiten geprüft |
| RULE-EXP | Sechs Wachstumskurven, EP-Ausbeute (flach, Gen 5 skaliert) | §8.1 | teilweise | ja | ja | Gen-5-Skalierung über Festkomma-Wurzel angenähert; Glücks-Ei/Tausch-Bonus fehlen |
| CAP-34 | Fangformeln je Generation: Gen 1 (Zufallsbereich und KP-Faktor je Balltyp, Status 25/12, Wackler über W/X), Gen 2 (Byte-KP, Statusbonus nur Schlaf/Frost wie im Original), Gen 3–4 (Wackelformel), Gen 5–6 (Wackelformel mit Schlaf/Frost ×2,5) | §8.6 | teilweise | statistisch je Generation | — | Balltyp in Gen 1 aus dem Modifikator abgeleitet (1× Basis, ≥1,5× Super, ≥2× Hyper); Gen-2-Wackelzahl angenähert; Gen-5-Gras-/Pokédex-Modifikator, kritische Fänge, Gen-5-Dreifachprüfung offen |
| EVO-LEVEL | Level-Entwicklung (Kurzform `evolves_at_level` und Methode `level_up`), nur nach tatsächlichem Levelaufstieg | §8.8 | Logik | ja | ja | — |
| EVO-METHOD | Entwicklungsmethoden als Daten: Auslöser Levelaufstieg, Item-Einsatz (`evolve`-Items aus der Tasche), Tausch; Bedingungen Mindestlevel, Freundschaft, Tageszeit (Tag/Nacht), Attacke, Attackentyp, Ort (auch Präfix), Geschlecht, getragenes Item (wird verbraucht), Teammitglied (Art/Typ), Angriff/Verteidigung-Verhältnis, Persönlichkeitswert, Tauschpartner; jede Bedingung erst ab ihrer Generation, Validierung meldet zu neue Methoden | §8.8 | teilweise | ja (je Generation) | ja | Tausch-Auslöser ohne Tauschsystem nur im Kern; Sonderfälle (zusätzliches Wesen bei Entwicklung, Regen, Konsole kopfüber, Zuneigung Gen 6) offen; Gen 2 nutzt die Freundschaftswerte von Gen 3 |
| EVO-FRIEND | Freundschaft steigt beim Levelaufstieg (Gen 2+: +5/+3/+2) | §8.8 | teilweise | ja | ja | Schritte, Items, Kampfunfähigkeit, Massage, Ball-Bonus offen |
| WORLD-CLOCK | Spieluhr (Tag/Nacht nach Gen-2-Grenzen), Startstunde und Tempo in `monforge.toml [world]`, im Spielstand gespeichert | §8.10 | teilweise | ja | ja | Echtzeituhr des Geräts, Wochentage und Jahreszeiten (Gen 5) offen |
| BTL-SINGLE | Einzelkampf (wild, Trainer) | §8.2 | teilweise | Integration, Determinismus | ja (laufender Kampf) | — |
| BTL-DOUBLE | Doppelkampf (wild, Trainer): Positionen, Zielwahl, Umleitung, Flächenattacken (alle Gegner / alle anderen), Partnerziel, Ersatz pro Slot | §8.2 | teilweise | Integration, Determinismus, Serde | ja (laufender Kampf) | Nur benachbarte Ziele über Positionen; Multi-, Dreifach-, Rotations-, Horden-, Himmels- und Umkehrkämpfe offen; — |
| BTL-ORDER | Priorität, Initiative, Gleichstand | §8.3 | Logik | ja | — | Wechsel-Priorität vor Attacken, Flucht vor Wechsel |
| BTL-ACC | Genauigkeit/Ausweichen mit Stufen; Gen-1-1/256-Fehlschlag bei `historic-extended` | §8.3 | teilweise | statistisch | — | Weitere Gen-1-Genauigkeitseigenheiten (Rundung der Stufen) offen |
| BTL-CRIT | Volltreffer je Generation; Gen 1 über die Basis-Initiative der Art (T = Basis/2, hohe Volltrefferquote ×8, max. 255 von 256) | §8.3 | teilweise | statistisch (Gen 1) | — | Gen-1-Energiefokus-Fehler offen |
| BTL-STATUS | Brand, Gift, schweres Gift, Paralyse, Schlaf, Frost; temporäre Zustände Verwirrung (`confuse`, 1–4 Versuche, 50 % Selbsttreffer mit typloser 40er-Physis-Attacke ohne Volltreffer) und Anziehung (`attract`, Gen 2+, nur verschiedene Geschlechter, 50 % Aussetzen, endet wenn der andere das Feld verlässt); beide enden beim Auswechseln | §8.3 | teilweise | ja (Verlauf, Statistik, Serde) | ja (laufender Kampf) | Annahmen: Prüfreihenfolge Zurückschrecken → Verwirrung → Anziehung → Paralyse; Dauer 1–4 für Gen 1–6. Offen: Fluch, Egelsamen, Bann, Folterknecht, Verhöhner, Festhalten/Klammer, Fähigkeits-Immunitäten (z. B. Tempomacher, Dösender) |
| BTL-STAGE | Statusstufen inkl. Volltreffer-Ignorieren | §8.3 | Logik | ja | ja | — |
| BTL-EFFECT | Effektbausteine: Werte, Status, Absorption, Rückstoß, Heilung, Mehrfachtreffer, Zurückschrecken, hohe Volltrefferquote, Wetter setzen; Seitenfelder: Bildschirme (`set_screen` reflect/light_screen – Gen 1 bis zum Verlassen des Nutzers, ab Gen 2 fünf Runden; Gen 1–2 Verdopplung der Vert./SpVert., Gen 3+ Endmodifikator 2048/4096 bzw. 2732/4096 mit Partner; Volltreffer ignorieren sie) und Eingangsfallen (`set_hazard`: Stachelfallen Gen 2 eine, Gen 3+ drei Lagen mit 1/8, 1/6, 1/4 KP, Flug-Typ/Schwebe-Fähigkeit immun; Splitterfalle Gen 4+ KP × Gesteins-Effektivität / 32), Inhalte vor ihrer Generation werden abgelehnt | §8.4 | teilweise | ja (`mechanics.rs`: reflect_*, spikes_*, stealth_rock_*; `example_project.rs`) | ja (Seitenzustand im Kampf) | Form- und Positionseffekte, weitere Felder (Giftspitzen, Nebel, Rückenwind, Terrain-artige Effekte), Entfernen von Fallen offen; Gen-1-Bildschirm-Feinheiten (z. B. Selbstverletzung durch Verwirrung) nicht nachgebildet; Effektphasen noch implizit |
| BTL-SWITCH | Wechsel, Ersatz nach Kampfunfähigkeit | §8.3 | teilweise | ja | ja | Zwangswechsel offen |
| BTL-FLEE | Flucht aus wilden Kämpfen | §8.3 | teilweise | — | — | Formel Gen 3+ für alle Generationen |
| BTL-STRUGGLE | Verzweifler bei leeren AP | §8.3 | Logik | — | — | — |
| BTL-EXP | EP-Verteilung, Levelaufstieg, Attackenlernen | §8.3 | teilweise | ja | ja | Auswahl-Dialog bei 4 bekannten Attacken liegt bei der UI (Event `MoveNotLearned`) |
| AI-BASIC | Zufalls-, Greedy- und Smart-KI (`ai` je Trainer: `random`/`greedy`/`smart`) mit Zielwahl, Partnerschaden bei Flächenattacken, Ersatzwahl, Bewertungsliste für Diagnose; Smart: Heil-Item aus der Trainertasche (`items`) unter 1/4 KP, Wechsel zu einer Reserve mit mindestens doppelter Schadenswertung, Zielverteilung mit dem Partner im Doppelkampf (Ausweichziel bei ≥ 3/4 Wertung); Planung pro Seite verhindert doppelte Reserven/Items | §8.5 | teilweise | ja (`mechanics.rs`: smart_ai_*) | — (aus Trainerdefinition abgeleitet) | Wertung ignoriert Werte, Fähigkeiten, Items und Statusattacken-Wirkung; keine Status-Heilung, kein Vorausschauen auf gegnerische Attacken; Gen-spezifisches KI-Verhalten der Originale nicht nachgebildet |
| CNT-PACK | JSON-Content (Arten, Attacken, Fähigkeiten, Items, Trainer, Karten inkl. Begegnungen, Aliase, Sprachdateien) mit Validierung; Laden aus Verzeichnis oder eingebettetem JSON | §6.3, §14 | teilweise | ja | — | Content-Schemaversion im Manifest (`[content] schema`, aktuell 1, unbekannte Versionen werden abgelehnt); automatische Content-Migration zwischen Schemaversionen offen, sobald es eine Version 2 gibt |
| CNT-PROJECT | `monforge.toml` mit Profil-/Feature-/Plattformprüfung | §7.4 | teilweise | ja | — | Modulabhängigkeiten über Features hinaus offen |
| SAVE-CORE | Versionierte Speicherstände, Prüfsumme, atomares Schreiben, Backup, Migrationen (Schema 1 → 2); Autosave nach Ereignissen und regelmäßige Checkpoints alle `checkpoint_steps` Schritte (`monforge.toml [world]`, Standard 64, 0 = aus); laufende Ereignisskripte inkl. offener Auswahl werden mit ihrer Ausführungsposition gespeichert | §13 | teilweise | ja | — | Mehrere Spielstand-Slots, Cloud-Sync, Speicherstand-Vorschau offen |
| CLI-BASE | `monforge profiles/validate/new/battle` (Teams, `--double`), `monforge build` (§15.1: Konfiguration, Inhalte, Ressourcenpaket mit `content.lock.json`-Prüfsummen, Desktop-Kompilierung und -Paket mit Startskript, `build-report.json` mit allen zehn Schritten) | §4, §15.1 | teilweise | ja (`tools/cli/tests/build.rs`) | — | Module, Asset-Konvertierung, Signieren und Start-Tests nur als Bericht (`skipped`/`external`); Mobile-Builds betten noch den Beispielinhalt ein, projektspezifische Mobile-Pakete offen |

### Kampf: Fähigkeiten, Items, Wetter

| ID | Feature | Konzept | Logik | Tests | Speicherbar | Bekannte Abweichungen / offen |
|---|---|---|---|---|---|---|
| BTL-ABILITY | Datengetriebene Fähigkeiten (Gen 3+): Typ-Immunität/Absorption, Pinch-Boost, Status-Immunität, Eintritts-Wertänderung, Eintritts-Wetter, Kontakt-Status, Volltreffer-Schutz, Anpassung, Techniker, Wetter-Initiative, Steinhaupt, Robustheit (Gen 5+), Wetter-Immunität | §8.3, §8.4 | teilweise | ja | ja | Fähigkeits-Attacken umgesetzt: `suppress_ability` (Gen 4+), `swap_abilities` (Gen 3+), `set_ability` (Gen 4+), jeweils bis zum Verlassen des Feldes, gespeicherte Kreaturen behalten ihre Fähigkeit (Tests `suppressed_abilities_*`, `skill_swap_*`); offen: Formwechsel, Sperrlisten (nicht tausch-/unterdrückbare Fähigkeiten), Eintrittseffekte nach Tausch (Gen 5+); Eintritts-Wetter dauert vor Gen 6 unbegrenzt |
| BTL-HELD | Getragene Items (Gen 2+): Typ-Boost, Überreste, Pinch-Heilbeere, Statusbeere, Wahl-Items mit Attackensperre, Leben-Orb, Fokusgurt (Gen 4+), Scope-Linse | §8.3, §8.12 | teilweise | ja | ja (Verbrauch) | Gen-spezifische Prozentwerte liegen im Content; Itemverlust/-tausch durch Attacken (`knock_off` Gen 3+, Gen 6 mit 1,5× Stärke; `steal_item` Gen 2+; `swap_items` Gen 3+) umgesetzt – abgeschlagene Items wirken bis Kampfende nicht und bleiben danach beim Träger, gestohlene/getauschte kehren nach Trainerkämpfen zurück und bleiben nach Wildkämpfen beim neuen Träger (Annahme, gilt für alle Generationen gleich); Klebe-Fähigkeiten, Schlüssel-/Brief-Items als nicht entfernbar offen |
| BTL-BAG | Taschen-Items im Kampf: Heilen, Status heilen, Beleben, AP auffüllen, X-Items, Bälle (Fang in allen Generationen) | §8.6, §8.12 | teilweise | ja | ja | Ballspezifische Bedingungen (Netz-, Flottball …) offen |
| BTL-WEATHER | Regen, Sonne, Sandsturm, Hagel (Gen 3+): Dauer, Schadensmodifikator, Restschaden, Sandsturm-SpV-Boost für Gestein (Gen 4+) | §8.3 | teilweise | ja | ja | Wetterabhängige Attacken (Genauigkeit, Kraft) offen |

### Welt (Vertical Slice)

| ID | Feature | Konzept | Logik | Tests | Speicherbar | Bekannte Abweichungen / offen |
|---|---|---|---|---|---|---|
| WORLD-MAP | Kachelkarten mit fester Legende, Kollision, Warps zwischen Karten, Kartenverbindungen ohne Warp (`connections` mit Seite und Versatz), NPC-Sichtbarkeit über Flags; Feldattacken (`field`): Surfen über Wasser, Zerschneiden kleiner Bäume (`c`), Felsen schieben mit Stärke (`O`, bis zum Kartenwechsel); Fahrrad (`use_effect: bike`, nur draußen, doppelte Laufgeschwindigkeit) | §8.10 | teilweise | ja (Welt- und Runtime-Tests) | ja (Karte, Position, Blickrichtung, Surfen, Fahrrad; Kartenänderungen bis zum Kartenwechsel) | Keine Ebenen/Höhen, Wasserfall, Blitz, Teleport/Fliegen; keine Orden-Bedingungen für Feldattacken; Felsschalter/Löcher offen; Kartenverbindungen werden nicht nahtlos gerendert (Nachbarkarte erscheint erst nach dem Übertritt) |
| ENC-GRASS | Wilde Begegnungen im hohen Gras mit gewichteten Slots und Levelbereichen; Slots je Tageszeit (`time`, ab Gen 2) | §8.7 | teilweise | ja (deterministisch, Gewichtung, Tageszeit) | — | Schwärme, Fähigkeits-Einflüsse (z. B. Begegnungsrate), Gen-spezifische Ratenformeln offen |
| ENC-METHOD | Begegnungsmethoden je Karte (`encounter_tables`): Höhle (jeder Schritt auf Boden/Weg), Surfen (Wasser), Angeln mit Alter/Guter/Super-Angel (`use_effect: fish`, Biss-Chance = `rate`) | §8.7 | teilweise | ja (Welt- und Runtime-Test) | — | Kopfnuss, Felszertrümmerung, Wimmelgras, Dunkelgras, Horden; Angel-Bissformeln je Generation (Annahme: datengetriebene Biss-Chance) |
| ENC-REPEL | Schutz-Items (`use_effect: repel`) mit Schrittzähler; halten wilde Wesen unter dem Level des ersten kampffähigen Teammitglieds fern (nicht beim Angeln) | §8.7 | teilweise | ja | ja (Restschritte im Spielstand) | Annahme: erstes kampffähiges Mitglied in allen Generationen; erneutes Benutzen überschreibt den Zähler (keine Gen-spezifische Sperre); keine Nachfrage beim Auslaufen |
| TRAINER | Trainerdefinitionen (Team, Attacken, Items, Belohnung, Doppelkampf), Sichtlinie, Niederlagen-Flag | §8.1, §8.5 | teilweise | ja | ja | Wiederholungskämpfe, Trainer-KI-Profile, Laufen zum Spieler offen |
| EVT-SCRIPT | Ereignisskripte: Text, Items geben/nehmen, Kreatur geben, Geld, Flags, Variablen (setzen, addieren, vergleichen), Verzweigung nach Flag/Item/Variable, Auswahl-Dialoge mit Zweigen, NPC- und Spielerbewegung, Blickrichtung, Heilen, Kampf, Warp, Laden, Pension; mitten im Skript (auch in offener Auswahl) speicherbar | §10 | teilweise | ja | ja | Bewegungen ohne Animation (sofortige Schritte); Positionen bewegter NPCs gelten bis zum Kartenwechsel und werden nicht gespeichert; Kamerafahrten, Warten, Zufall, parallele Ereignisse offen |
| INV-BAG | Tasche mit Fächern, Stapelgrenze 999, Items außerhalb des Kampfes (Heilen, Status, Beleben, AP) | §8.12 | teilweise | ja | ja | Sortieren, Registrieren, Läden, Wegwerfen offen |
| INV-PARTY | Team-Reihenfolge; Boxen je Edition (Gen 1: 12×20, Gen 2: 14×20, Gen 3: 14×30, Gen 4: 18×30, Gen 5: 24×30, Gen 6: 31×30) mit Boxwechsel, Ein-/Auslagern und Ablage in die nächste freie Box beim Fang; Items geben/nehmen (ab Gen 2, keine Basis-Items); Spitznamen über eine Namenseingabe mit Buchstabengruppen (Länge je Edition: 10, ab Gen 6 12 Zeichen; leer = Artname); mindestens ein kampffähiges Wesen im Team | §8.12 | teilweise | ja (aktuelle Box im Spielstand) | ja | Box-Namen/-Hintergründe, Wesen freilassen, Gen-1-Boxwechsel nur mit Speichern offen |
| L10N-STRINGS | Lokalisierung: `strings.<sprache>.json`, Sprachen und Standard in `monforge.toml`, Dialoge als `text.*`-Schlüssel, Prüfung auf fehlende Übersetzungen, Sprachwechsel auf dem Titelbildschirm, gewählte Sprache im Spielstand; eingebaute UI-Texte (`ui.*`) für Deutsch und Englisch, vom Projekt überschreibbar | §12.4 | teilweise | ja | — | weitere Sprachen fallen für UI-Texte auf Englisch zurück; keine Pluralregeln |
| SHOP | Läden per Skript (`shop`), Kaufen, Verkaufen zum halben Preis, Basis-Items nicht handelbar | §8.12 | teilweise | ja | ja | Mengenwahl, Rabatte, wechselndes Sortiment offen |
| BREED | Zucht (Gen 2+): Pension mit zwei Plätzen, EP pro Schritt mit Attackenlernen, Gebühr; Ei-Gruppen inkl. Universalpartner und „nicht zuchtfähig“; Eichance 70/50/20 % nach Art und Trainer; Nachkomme = Grundform des Artelternteils; DV-Vererbung Gen 2 (Verteidigung, Spezial ±8, Schillern aus DVs); 3 IVs Gen 3+, Kraft-Items Gen 4+, 5 IVs mit `breed_iv_count` Gen 6; Wesens-Item je Edition (Smaragd/Gen 4 Mutter 50 %, SW beide 50 %, S2W2+ 100 %); Fähigkeitsslot Gen 5+ (80 %); Ei-Attacken vom Vater (Gen 6 von beiden) und gemeinsame Level-Attacken; Schlüpfstufe 5/1, Schritte je Zyklus 256/255/257, schnelleres Schlüpfen per Fähigkeit; Pension per Skript-Op `daycare`, Eier im Team | §8.9 | teilweise | ja (je Generation, statistisch) + Headless-Durchlauf | ja | Rauch-Items/Babyformen, Ball-Vererbung, Masuda-Methode, Formvererbung, TM-Vererbung, Gen-3-IV-Eigenheit, zweite Pension (Gen 2) und Ovales Amulett offen; Eier belegen Teamplätze, erscheinen aber nicht als Kampfslot; Gen-2-Eichance nach DV-Ähnlichkeit vereinfacht |
| QUEST-DEMO | Beispielregion: Zuhause, Stadt, Labor, Route 1, Startkreatur, Holquest, zwei Trainer | §19 | — | Headless-Durchspieltest | ja | Eigene Inhalte, keine Originalinhalte |

## Runtime und Plattformen (Phase 1)

| ID | Feature | Konzept | Stand | Tests | Bekannte Abweichungen / offen |
|---|---|---|---|---|---|
| RT-CORE | Bevy-0.20-Runtime, getrennt in fensterlose Logik (`LogicPlugin`) und Darstellung (`PresentationPlugin`) | §5.1, §6.2 | teilweise | 5 Headless-Integrationstests | — |
| RT-BATTLE-UI | Kampfbildschirm: Einzel- und Doppelkampf, KP-Animation, Trefferblitz, Log; Untermenüs Tasche, Team (Wechsel), Zielwahl, Ersatzwahl nach Kampfunfähigkeit | §12.4 | teilweise | Screenshot-Smoke-Test (Linux, Software-Vulkan) | Platzhalter-Grafik (Typfarben statt Sprites) |
| RT-INPUT | Tastatur, Gamepad (Steuerkreuz, Stick, Tasten), Maus und Touch über dieselben Befehle | §12.3 | teilweise | Logik indirekt; Maus manuell geprüft | Tastenbelegung nicht konfigurierbar; Gamepad und Touch nicht auf Geräten geprüft |
| RT-AUDIO | Prozedurale Soundeffekte und Musikschleife (WAV-Synthese ohne Assets), Pause im Hintergrund | §12.2 | teilweise | WAV-Format | Kein Audio-Gerät im CI; Lautstärke-Einstellungen offen |
| RT-WORLD | Overworld-Darstellung (Platzhalter-Kacheln), Kamera folgt dem Spieler, Laufanimation, Eingabepuffer, Touch-Steuerkreuz, Dialoge, Kampf aus der Welt, Niederlage → nach Hause | §8.10, §12 | teilweise | 3 Headless-Tests (Quest, Niederlage, Gras) + manuell | Keine Sprites/Tilesets, keine Animationen von NPCs |
| RT-FONT | Eingebettete Schrift mit Umlauten (JetBrains Mono, Apache-2.0) | §12.4 | Logik | manuell | Lokalisierung offen |
| RT-SAVE | Autosave nach jeder Runde, Speichern bei `WillSuspend`/Beenden, Fortsetzen eines laufenden Kampfes nach Neustart | §7.4, §13 | teilweise | ja (Headless + manuell) | Nur ein Speicherplatz |
| RT-PLATFORM | Speicherorte je Plattform; Desktop-Launcher `monforge-play`; Mobile-Einstieg (`cdylib`/`staticlib`, `#[bevy_main]`); signierte Android-APK | §15 | teilweise | Builds in CI (Linux, Windows, macOS, Android-APK, iOS `.a`); Android-Emulator: Start, Vulkan-Rendering, Touch, Hintergrund/Fortsetzen, Spielstand | Xcode-Paketierung, Release-Signierung und Tests auf echten Geräten (Abnahmekriterien §15.2) offen |

## Noch nicht begonnen

Alle
Zusatzmodule (§9), Multiplayer/Server (§11), 2D-Sprite-/3D-Rendering und
Animation (§12.1), MonForge Studio (§14.1).
