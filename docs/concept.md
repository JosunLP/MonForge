# MonForge – Konzept für ein Rust-Framework für Pokémon-Spiele

**Status:** Produkt- und Architekturkonzept  
**Zielplattformen:** Windows, macOS, Linux, Android und iOS  
**Implementierungssprache:** Rust  
**Funktionsumfang:** Gameplay-Systeme der Pokémon-Hauptspiele der Generationen 1–6 einschließlich Zusatzeditionen und Remakes

---

## 1. Zusammenfassung

MonForge ist ein spezialisiertes Game-Development-Framework für die Entwicklung von Pokémon-Spielen und eigenständigen Creature-Collecting-RPGs.

Das Framework liefert die Kernfunktionen der Pokémon-Hauptspiele aus Generation 1–6 vollständig implementiert. Entwickler sollen Regionen, Geschichten, Karten, Kreaturen und Spielinhalte erstellen können, ohne grundlegende Systeme wie Kämpfe, Zucht, Entwicklung, Tauschen oder Wettbewerbe selbst programmieren zu müssen.

Die fertigen Spiele laufen auf:

- Windows
- macOS
- Linux
- Android
- iOS

MonForge trennt drei Bereiche konsequent voneinander:

1. **Spielregeln:** Mechaniken und editionsabhängiges Verhalten.
2. **Präsentation:** 2D-Pixelgrafik, hybride Darstellung oder vollständiges 3D.
3. **Plattform:** Eingabe, Dateisystem, Anwendungslebenszyklus und Distribution.

Dadurch kann beispielsweise ein Spiel die Grafik eines klassischen Pixel-RPGs mit Gen-6-orientierten Regeln und einer nativen Touch-Oberfläche kombinieren.

> **Leitgedanke:** Die Engine liefert die Mechaniken. Das Spiel liefert die Welt und die Inhalte.

---

## 2. Produktziele

### 2.1 Hauptziele

MonForge soll:

- Alle Kernsysteme der Hauptspiele aus Generation 1–6 mitliefern.
- Editionsspezifische Mechaniken über geprüfte Regelprofile bereitstellen.
- Spiele ohne Änderungen am Engine-Quellcode ermöglichen.
- Rust-basierte Erweiterungen für individuelle Anforderungen unterstützen.
- 2D-, Hybrid- und 3D-Spiele ermöglichen.
- Auf allen fünf Zielplattformen funktionale Gameplay-Parität bieten.
- Einen integrierten Editor und eine automatisierbare Build-Pipeline bereitstellen.
- Offline vollständig spielbare Einzelspieler-Spiele ermöglichen.
- Tauschen und Mehrspieler-Kämpfe als integrierte Kernfunktionen anbieten.

### 2.2 Definition von „mitgeliefert“

Ein Feature gilt nur dann als mitgeliefert, wenn es über folgende Bestandteile verfügt:

- Fertige Spiellogik.
- Eine verwendbare Standardoberfläche.
- Konfiguration und Unterstützung im Editor.
- Speicher- und Ladefähigkeit.
- Tastatur-, Controller- und Touch-Bedienung, soweit relevant.
- Automatisierte Tests.
- Dokumentation.
- Ein ausführbares Beispiel.

**Eine Schnittstelle, ein Event-Hook oder eine Skripting-Möglichkeit allein erfüllt diese Definition nicht.**

### 2.3 Zielgruppen

- Entwickler von Pokémon-Fanprojekten.
- Indie-Teams mit eigenen Creature-Collecting-Spielen.
- Content-Autoren ohne tiefe Programmierkenntnisse.
- Rust-Entwickler, die eigene Spielmechaniken ergänzen möchten.
- Teams mit plattformübergreifenden Veröffentlichungszielen.

---

## 3. Umfang und Abgrenzung

### 3.1 Referenzspiele

Der Funktionsumfang orientiert sich an:

| Generation | Referenzeditionen |
|---|---|
| 1 | Rot/Blau, Gelb; regionale Varianten bei relevanten Abweichungen |
| 2 | Gold/Silber, Kristall |
| 3 | Rubin/Saphir, Smaragd, Feuerrot/Blattgrün |
| 4 | Diamant/Perl, Platin, HeartGold/SoulSilver |
| 5 | Schwarz/Weiß, Schwarz 2/Weiß 2 |
| 6 | X/Y, Omega Rubin/Alpha Saphir |

Jedes Referenzspiel erhält ein eigenes Feature-Inventar. Der nachfolgende Katalog bildet die Architektur und Produktgrenzen ab; die endgültige Vollständigkeit wird editionsweise geprüft.

### 3.2 Im Umfang enthalten

- Allgemeine Gameplay-Systeme.
- Editionsspezifische Kernmechaniken.
- Nebenaktivitäten und deren Regelvarianten.
- Lokale und netzwerkbasierte Kommunikation.
- Vergleichbare Funktionsweise hardwareabhängiger Interaktionen.
- Präsentationsvorlagen für die unterschiedlichen Generationenstile.

### 3.3 Nicht Bestandteil der Vollständigkeitszusage

- Originalkarten, Geschichten und Dialoge.
- Originalgrafiken, Animationen und Musik.
- Hardwareemulation.
- ROM-Hacking.
- Verbindung zu Originalspielen oder Nintendo-Diensten.
- Automatische Reproduktion sämtlicher historischer Programmfehler.
- Systeme späterer Generationen.
- Spin-offs, sofern sie nicht ausdrücklich als Erweiterung aufgenommen werden.
- Ein MMO-Backend.

Die Nachbildung einer historischen Benutzeroberfläche ist optional. Die zugehörige Gameplay-Funktion muss jedoch vorhanden sein.

### 3.4 Rechtliche Trennung

MonForge wird ohne nicht lizenzierte Pokémon-Assets, Markenbestandteile oder kopierte Originalinhalte ausgeliefert.

Die offizielle Demonstration verwendet eine eigenständige Welt mit eigenen Kreaturen und Ressourcen. Die Nutzung des Frameworks verleiht keine Rechte an Pokémon-Inhalten; auch kostenlose Fanprojekte benötigen eine gesonderte rechtliche Bewertung.

---

## 4. Produktbestandteile

| Bestandteil | Verantwortung |
|---|---|
| **MonForge Core** | Regeln, Datenmodelle und deterministische Simulation |
| **MonForge Runtime** | Darstellung, Audio, UI und Spielausführung |
| **MonForge Studio** | Visueller Editor für Inhalte und Konfiguration |
| **MonForge CLI** | Projektverwaltung, Validierung, Tests und Builds |
| **MonForge Server** | Selbst hostbare Kommunikations- und Mehrspielerdienste |
| **MonForge SDK** | Erweiterungsschnittstellen, Vorlagen und Dokumentation |
| **MonForge Test Suite** | Regel-, Integrations- und Plattformprüfungen |

MonForge Studio ist zunächst eine Desktop-Anwendung für Windows, macOS und Linux. Die erzeugten Spiele unterstützen alle fünf Zielplattformen.

---

## 5. Architekturprinzipien

### 5.1 Trennung von Simulation und Darstellung

Der Spielkern verarbeitet Aktionen und erzeugt semantische Ereignisse.

```text
Spielereingabe
    → Spielaktion
    → Validierung
    → Zustandsänderung
    → Spielereignisse
    → Animation, Audio und Benutzeroberfläche
```

Eine Kampfanimation verändert beispielsweise keine Lebenspunkte. Der Kern berechnet den Schaden und erzeugt ein Ereignis, das die Runtime visualisiert.

Damit bleiben Spielzustände korrekt, wenn:

- Animationen übersprungen werden.
- Die Framerate schwankt.
- Die Anwendung pausiert.
- Ein Netzwerkclient verzögert reagiert.
- Ein Kampf ohne grafische Oberfläche getestet wird.

### 5.2 Deterministischer Kern

Für identische Ausgangszustände und Aktionen soll der Kern identische Ergebnisse erzeugen.

Dafür gelten:

- Definierter Zufallsalgorithmus.
- Serialisierbarer Zufallszustand.
- Stabile Verarbeitungsreihenfolgen.
- Explizite Rundungsregeln.
- Integer-Arithmetik für relevante Regelberechnungen.
- Keine Abhängigkeit von Render-Framerate oder Systemzeit.
- Versionierte Regeln und Content-Pakete.

Zeitabhängige Weltmechaniken verwenden eine explizite Zeitquelle. Deren Werte werden als Eingabe an die Simulation übergeben.

### 5.3 Datengetriebene Inhalte

Arten, Attacken, Items, Trainer und Begegnungen werden als typisierte Inhalte definiert.

Grundlegende Mechaniken bleiben getestete Engine-Funktionen. Content-Dateien konfigurieren diese Funktionen, statt sie mit beliebigen Skripten nachzubauen.

### 5.4 Modularität ohne Funktionsauslagerung

Alle zugesagten Module gehören zur offiziellen Distribution.

Ein Spiel darf unbenötigte Module deaktivieren. Es muss sie aber nicht selbst implementieren.

Modulabhängigkeiten werden explizit beschrieben und vom Editor sowie Build-System geprüft.

---

## 6. Technologiekonzept

### 6.1 Rust-Spielkern

Der Core verwendet reines Rust und ist unabhängig von:

- Rendering.
- Fensterverwaltung.
- Audio.
- Betriebssystem-APIs.
- Editor.
- Netzwerktransport.

Dadurch lässt er sich in Spielclients, Tests, Simulationstools und Servern wiederverwenden.

### 6.2 Runtime

Als vorgesehene Runtime-Grundlage dient Bevy hinter einer eigenen Integrationsschicht.

Die konkrete Engine-Version und ihre Eignung werden durch einen frühen Plattformprototyp festgelegt. Insbesondere Android- und iOS-Betrieb, App-Lifecycle und Release-Paketierung sind technische Freigabekriterien.

Engine-spezifische Datentypen dürfen nicht in öffentliche Domain-Modelle gelangen.

### 6.3 Content-Formate

- TOML für Projektkonfiguration.
- JSON für strukturierte Autoreninhalte.
- Geeignete Standardformate für Bilder, Audio und 3D-Ressourcen.
- Kompilierte, versionierte Pakete für Release-Builds.

Binäre Release-Pakete sind ein Build-Ergebnis, nicht das primäre Autorenformat.

### 6.4 Erweiterungsmodell

- Statisch eingebundene Rust-Crates für native Erweiterungen.
- Deklarative Events für Story und Weltinteraktionen.
- Datenpakete für zusätzliche Inhalte.
- Keine verpflichtende JIT-Ausführung.
- Keine verpflichtend dynamisch geladenen nativen Plugins.

Dies hält Desktop- und Mobile-Versionen architektonisch konsistent.

---

## 7. Regel-, Präsentations- und Plattformprofile

### 7.1 Regelprofile

Regelprofile definieren unter anderem:

- Werteberechnung.
- Schadensformeln.
- Typentabellen.
- Attacken- und Fähigkeitseffekte.
- Fangregeln.
- Zucht und Entwicklung.
- Itemverbrauch.
- Begegnungsregeln.
- Verfügbare Kampfformate.
- Sondermechaniken.

Die Profile orientieren sich an Editionen, nicht ausschließlich an Generationen.

### 7.2 Kompatibilitätsmodi

- **Editionsorientiert:** dokumentierte Regeln einer Referenzedition.
- **Historisch erweitert:** zusätzlich ausgewählte, ausdrücklich getestete Eigenheiten.
- **Modernisiert:** bewusste Korrekturen und Komfortfunktionen.
- **Benutzerdefiniert:** individuell zusammengestellte Regeln.

Bekannte Abweichungen werden veröffentlicht. Ein Profilname allein ist kein Versprechen vollständiger Bug-Kompatibilität.

### 7.3 Präsentationsprofile

| Profil | Darstellung |
|---|---|
| Classic Mono | Reduzierte Palette und einfache Tiles |
| Classic Color | Früher farbiger Pixelstil |
| Advanced Pixel | Detailliertere Tilemaps und Sprites |
| Hybrid | Kombination aus 3D-Welt und Sprites |
| Animated Pixel | Animierte Sprites und dynamische Kameras |
| Stylized 3D | 3D-Welt, Modelle und Kamerasequenzen |

### 7.4 Plattformprofile

Plattformprofile steuern:

- Eingabe.
- UI-Anordnung.
- Qualitätsstufen.
- Ressourcenbudgets.
- Texturvarianten.
- Paketierung.
- Native Dienste.

Beispiel einer vorgesehenen Projektkonfiguration:

```toml
[game]
id = "org.example.creaturequest"
title = "Creature Quest"

[rules]
profile = "gen6-oras"
compatibility = "modernized"

[presentation]
profile = "advanced-pixel"
logical_resolution = [384, 216]

[platforms]
enabled = ["windows", "macos", "linux", "android", "ios"]

[features]
breeding = true
contests = true
secret_bases = true
online_trade = true

[mobile]
orientation = "landscape"
touch_controls = true
```

Ungültige Kombinationen werden vor dem Build erkannt.

---

## 8. Vollständiger Gameplay-Funktionsumfang

### 8.1 Kreaturen und Trainer

- Arten und Formen.
- Typen.
- Basiswerte.
- DV-/Stat-Experience-Systeme.
- IV-/EV-Systeme.
- Erfahrung, Wachstumskurven und Level.
- Wesen.
- Geschlecht.
- Fähigkeiten und versteckte Fähigkeiten.
- Schillernde Varianten.
- Freundschaft und getrennte Zutraulichkeitswerte.
- Pokérus.
- Gehaltene Items.
- Herkunft, ursprünglicher Trainer und Fangdaten.
- Spitznamen und Markierungen.
- Bänder und Auszeichnungen.
- Gehorsam.
- Formwechsel innerhalb und außerhalb von Kämpfen.
- Traineridentität, Aussehen und Fortschritt.

Definitionen und Instanzen werden getrennt modelliert: Eine Artdefinition ist nicht dasselbe wie ein individuelles Teammitglied.

### 8.2 Kampfformate

- Einzelkämpfe.
- Doppelkämpfe.
- Multikämpfe.
- Dreifachkämpfe.
- Rotationskämpfe.
- Massenbegegnungen.
- Himmelskämpfe.
- Umkehrkämpfe.
- Wilde Kämpfe.
- Trainerkämpfe.
- Safari-Begegnungen.
- Tutorials und geskriptete Sonderkämpfe.

Positionen, Reichweiten, Trainerzuordnung und Aktionsauswahl sind eigenständige Teile des Kampfmodells.

### 8.3 Kampfmechaniken

- Aktionsvalidierung.
- Priorität und Initiative.
- Gleichstandsauflösung.
- Genauigkeit und Ausweichen.
- Volltreffer.
- Schadensberechnung.
- Physisch/spezial-Zuordnung nach Regelprofil.
- Statusprobleme und temporäre Zustände.
- Statusstufen.
- Wetter und Terrain.
- Barrieren und Feldeffekte.
- Eintrittseffekte.
- Mehrfachtreffer.
- Mehrzügige und verzögerte Aktionen.
- Rückstoß und Absorption.
- Wechsel und Zwangswechsel.
- Flucht.
- Item- und Fähigkeitseffekte.
- Kopieren und Transformation.
- Mega-Entwicklung.
- Proto-Reversion.
- Kampfunfähigkeit und Ersatzpositionen.
- Erfahrung und Belohnungen.

Die Engine muss sämtliche mechanischen Effektklassen bis Gen 6 einschließlich relevanter Sonderfälle unterstützen.

### 8.4 Effektarchitektur

Häufige Effekte werden über wiederverwendbare Bausteine modelliert:

- Schaden.
- Heilung.
- Statusänderung.
- Werteänderung.
- Feldeffekt.
- Iteminteraktion.
- Formwechsel.
- Positionswechsel.

Besondere Mechaniken erhalten dedizierte Rust-Handler.

Die Verarbeitung erfolgt in expliziten Phasen mit festgelegter Priorität und Konfliktauflösung. Dadurch werden Interaktionen nachvollziehbar und testbar.

### 8.5 Trainer-KI

- Wilde Aktionsauswahl.
- Einfache und fortgeschrittene Trainerprofile.
- Typen- und Schadensbewertung.
- Wechselentscheidungen.
- Itemeinsatz.
- Team- und Partnersynergien.
- Wetter- und Statusstrategien.
- Konfigurierbare Wissensgrenzen.
- Editionsorientierte Verhaltensprofile.
- Diagnoseansicht für Entscheidungen.

Die KI erhält nicht automatisch Zugriff auf unbekannte gegnerische Informationen.

### 8.6 Fangsystem

- Editionsabhängige Fangberechnung.
- Ball-spezifische Effekte.
- Fangbeschränkungen.
- Safari-Regeln.
- Sonderbedingungen.
- Teamaufnahme oder Lagerübertragung.
- Spitznamenvergabe.
- Pokédex-Aktualisierung.
- Relevante Fanganimationen und Rückmeldungen.

### 8.7 Begegnungen

- Gras, Höhlen und Wasser.
- Angeln.
- Statische Begegnungen.
- Einmalige Begegnungen.
- Tageszeit-, Wetter- und Jahreszeitabhängigkeit.
- Wandernde Pokémon.
- Schwärme.
- Lockmittel.
- Radar- und Suchmechaniken.
- Ketten.
- Versteckte Begegnungen.
- Begegnungen mit mehreren Gegnern.
- Bedingungen für erneutes Auftauchen.
- Editionsspezifische Übertragungs- und Fangaktivitäten als eigenständige Module.

### 8.8 Entwicklung

Fertige Bedingungen für:

- Level.
- Entwicklungsitems.
- Tausch.
- Tausch mit Item.
- Freundschaft.
- Zutraulichkeit und weitere kombinierte Voraussetzungen.
- Tageszeit.
- Geschlecht.
- Bekannte Attacken.
- Teamzusammensetzung.
- Ort und Umgebung.
- Wertevergleiche.
- Besondere editionsspezifische Auslöser.
- Abbruch und Blockierung.

Hardwareabhängige Auslöser erhalten eine gleichwertige, plattformübergreifende Alternative.

### 8.9 Zucht und Aufzucht

- Pension und Abholung.
- Zuchtkompatibilität.
- Ei-Gruppen.
- Sonderregeln für Zuchtpartner.
- Ei-Erzeugung.
- Vererbung von Attacken, Werten, Wesen und Fähigkeiten.
- Itemabhängige Vererbung.
- Nachkommen- und Formregeln.
- Ball-Vererbung nach Regelprofil.
- Schillernd-Wahrscheinlichkeiten.
- Ei-Zyklen.
- Schlüpfen.
- Beschleunigungseffekte.
- Editionsabhängiges Lernen und Vergessen von Attacken in der Pension.

### 8.10 Overworld und Fortbewegung

- Tilebasierte und freie Bewegung.
- Vier- und Acht-Richtungs-Steuerung.
- Laufen und Rennen.
- Fahrradvarianten.
- Rollschuhe.
- Surfen.
- Tauchen.
- Wasserfälle und Strömungen.
- Schnellreise.
- Frei steuerbare Flugsequenzen.
- Begleitende Pokémon.
- NPC-Routen.
- Trainer-Sichtlinien.
- Brücken und Höhenebenen.
- Sprungkanten.
- Eisflächen.
- Schiebepuzzles.
- Feldattacken.
- Türen, Aufzüge und Fahrzeuge.
- Dunkelheit und Sichtbeschränkungen.
- Wetter, Tageszeiten, Wochentage und Jahreszeiten.
- Versteckte Items und Suchgeräte.
- Beerenanbau.

Die logische Karte ist unabhängig von ihrer visuellen Darstellung. Eine automatische hochwertige Umwandlung zwischen 2D- und 3D-Karten wird nicht vorausgesetzt.

### 8.11 Weltfortschritt und Events

- Starterauswahl.
- Arenen und Orden.
- Zugangsbeschränkungen.
- Liga und Ruhmeshalle.
- Rivalen- und Storykämpfe.
- Wiederkämpfe.
- Geschenke und Auswahlbelohnungen.
- Fossil-Wiederbelebung.
- Tages- und Wochenereignisse.
- Kontakte und Nachrichten.
- Postgame.
- Mehrere Regionen.
- Dialoge und Zwischensequenzen.
- Persistente Flags.
- Questverwaltung als Autorenhilfe.

### 8.12 Inventar und Verwaltung

- Teamverwaltung.
- Zusammenfassungsansichten.
- Attackenlernen und Vergessen.
- Attacken-Erinnerer und -Lehrer.
- TM-/VM-Systeme.
- Editionsabhängiger Itemverbrauch.
- Beutel und Kategorien.
- Shops und Währungen.
- Heilzentren.
- Boxen und Lagerverwaltung.
- Pokédex.
- Trainerpass.
- Weltkarte.
- Registrierte Basis-Items.
- Kleidung und Anpassung.
- Einstellungen.
- Speichern und Laden.

---

## 9. Editionsspezifische Zusatzmodule

Diese Systeme gehören zum offiziellen Lieferumfang, bleiben aber pro Projekt deaktivierbar.

| Modulgruppe | Umfang |
|---|---|
| Wettbewerbe | Unterschiedliche Wettbewerbsformen und Bewertungsregeln |
| Wettbewerbsvorbereitung | Pokériegel, Knurspe, Kondition und Herstellung |
| Sport | Pokéathlon-artige Disziplinen und Wertung |
| Auftritte | Musicals und Filmherausforderungen |
| Kampfeinrichtungen | Kampfturm, Kampfzonen, Kampfmetro, Kampfhaus und Turniere |
| Wohnen | Geheimbasen und Dekoration |
| Untergrund | Erkundung, Ausgrabungen und zugehörige Interaktionen |
| Pflege | Füttern, Interaktion und Zutraulichkeit |
| Training | Supertraining und Trainingshilfen |
| Kommunikation | Geschenkverteilung und Austausch von Zusatzdaten |
| Weitere Nebenaktivitäten | Editionsbezogene Minispiele und Einrichtungen aus dem Feature-Inventar |

Module dürfen nicht auf eine oberflächlich ähnliche Universalmechanik reduziert werden. Unterschiedliche Wettbewerbs- oder Kampfzonenregeln erhalten eigenständige Implementierungen.

---

## 10. Event- und Skripting-System

### 10.1 Aufgaben

Das Event-System steuert:

- Dialoge.
- Storybedingungen.
- NPC-Verhalten.
- Zwischensequenzen.
- Belohnungen.
- Rätsel.
- Übergänge.
- Aufrufe vorhandener Gameplay-Systeme.

Beispiel:

```text
OnInteract
  IfFlag "starter_received"
    ShowDialogue "professor.after_starter"
  Else
    ShowDialogue "professor.choose_starter"
    ChooseStarter
    SetFlag "starter_received"
```

### 10.2 Anforderungen

- Typisierte Variablen.
- Statische Referenzprüfung.
- Verzweigungen und Bedingungen.
- Warten auf Spielereingaben oder Animationen.
- Serialisierbare Ausführungsposition.
- Begrenzte Arbeit pro Update.
- Debugger mit Haltepunkten.
- Fehlerberichte mit Quellposition.
- Keine unkontrollierten Datei- oder Netzwerkzugriffe.

Grundlegende Kampf- oder Zuchtregeln werden nicht in Story-Skripten implementiert.

---

## 11. Multiplayer und Backend

### 11.1 Mitgelieferte Funktionen

- Direkttausch.
- Tauschbedingte Entwicklung.
- Online-Kämpfe.
- Mehrspieler-Kampfformate.
- Lokale Netzwerkverbindungen, soweit verfügbar.
- Freundeslisten und Lobbys.
- GTS-artige Tauschangebote.
- Wundertausch.
- Geschenk- und Eventverteilung.
- Austausch von Geheimbasen und Zusatzdaten.

### 11.2 Netzwerkarchitektur

- Gemeinsames, versioniertes Protokoll.
- Autoritative Servervalidierung für öffentliche Dienste.
- Getrennte öffentliche und geheime Kampfzustände.
- Wiederverbindung.
- Timeouts.
- Persistente Tauschtransaktionen.
- Kompatibilitätsprüfung von Regeln und Content.
- Selbst hostbarer Referenzserver.

Ein Client darf bei Online-Kämpfen nicht den vollständigen geheimen Zustand des Gegners erhalten.

### 11.3 Tauschsicherheit

Tauschvorgänge benötigen eine persistente Zustandsmaschine:

```text
Angeboten
    → Beidseitig bestätigt
    → Reserviert
    → Verbindlich übertragen
    → Auf beiden Seiten bestätigt
```

Wiederholte Nachrichten müssen idempotent verarbeitet werden. Verbindungsabbrüche dürfen keine Duplikation oder Vernichtung verursachen.

### 11.4 Vertrauensmodelle

Die Engine unterscheidet:

- **Private Spiele:** lokale Spielstände, begrenzte Manipulationssicherheit.
- **Öffentliche Tauschnetze:** serverseitige Prüfung und Herkunftsverwaltung.
- **Strenge Online-Ökonomie:** serverseitig autoritative Besitzstände.

Ein frei editierbarer Offline-Spielstand kann nicht gleichzeitig uneingeschränkt als manipulationssichere Online-Wahrheit gelten.

---

## 12. Darstellung, Audio und Benutzeroberfläche

### 12.1 Rendering

- Pixelgenaue 2D-Darstellung.
- Tilemaps und Spriteanimationen.
- Hybride Szenen.
- 3D-Modelle und Skelettanimationen.
- Kamerasysteme.
- Kampfinszenierung.
- Partikel.
- Qualitätsprofile.
- Ressourcenstreaming.

### 12.2 Audio

- Musikwechsel.
- Kampf- und Umgebungsgeräusche.
- Kreaturenrufe.
- Lautstärkekategorien.
- Übergänge und Überblendungen.
- Plattformgerechter Umgang mit Audio-Unterbrechungen.

### 12.3 Eingabe

Die Runtime verarbeitet semantische Aktionen:

- `Move`
- `Confirm`
- `Cancel`
- `Interact`
- `OpenMenu`

Diese werden auf Tastatur, Controller und Touch abgebildet.

### 12.4 UI und Zugänglichkeit

- Responsive Layouts.
- Skalierbare Texte.
- Touch-gerechte Interaktionsflächen.
- Controller-Navigation.
- Frei belegbare Eingaben.
- Einstellbare Textgeschwindigkeit.
- Überspringbare Animationen.
- Reduzierte Bewegung und Blitzeffekte.
- Informationen nicht ausschließlich durch Farbe.
- Lokalisierung mit sprachabhängigen Layouts.

Historische Dual-Screen-Anordnungen sind optional. Die Standardoberflächen werden für einzelne PC- und Smartphone-Bildschirme gestaltet.

---

## 13. Speicherstände und Migrationen

Spielstände sind versionierte Domain-Daten, keine Speicherabbilder der Runtime.

### 13.1 Gespeicherte Informationen

- Schema-Version.
- Regelprofil und Regelversion.
- Content-Version.
- Spieler- und Weltzustand.
- Team und Lager.
- Inventar.
- Fortschritt.
- Event-Ausführungsposition.
- Zufallszustände.
- Laufende Offline-Kämpfe.
- Netzwerk-Transaktionsreferenzen.

### 13.2 Robustheit

- Temporäres Schreiben.
- Integritätsprüfung.
- Plattformgerechter atomarer Austausch.
- Backups.
- Regelmäßige Checkpoints.
- Migrationstests.
- Wiederherstellung nach beschädigten Dateien.

Es wird nicht ausschließlich beim Beenden gespeichert. Mobile Betriebssysteme können Anwendungen ohne verlässlichen Abschluss-Callback schließen.

Online-Kämpfe werden über den Server wiederhergestellt, nicht durch einseitiges Zurückladen eines lokalen Spielstands.

---

## 14. Content-Pipeline und Editor

### 14.1 MonForge Studio

Der Editor bietet:

- Projektassistent.
- Regelprofil-Konfiguration.
- Kreaturen-, Attacken-, Fähigkeits- und Itemeditor.
- Karteneditor.
- Begegnungseditor.
- Trainereditor.
- Dialog- und Eventeditor.
- Konfiguration sämtlicher Zusatzmodule.
- Lokalisierungsverwaltung.
- UI-Vorschau.
- Asset-Verwaltung.
- Build-Oberfläche.

### 14.2 Diagnosewerkzeuge

- Kampf-Debugger.
- Anzeige der Schadensmodifikatoren.
- Ereignisprotokoll.
- KI-Entscheidungsansicht.
- Start an beliebiger Kartenposition.
- Testkämpfe ohne vollständigen Spielstart.
- Prüfung unerreichbarer Inhalte.
- Prüfung fehlender Referenzen.
- Vorschau verschiedener Seitenverhältnisse.
- Hot Reload geeigneter Entwicklungsinhalte.

Editor und Spiel verwenden dieselben Validatoren und dieselbe Gameplay-Implementierung.

### 14.3 Content-Identität

Alle Inhalte besitzen stabile IDs und Namensräume.

Umbenennen oder Umordnen von Dateien darf nicht automatisch Spielstände zerstören. Entfernte Inhalte benötigen Migrations- oder Ersatzregeln.

---

## 15. Plattform- und Build-Konzept

| Ziel | Primäre Architektur | Vorgesehene Artefakte |
|---|---|---|
| Windows | x86-64 | Anwendung, ZIP oder Installer |
| macOS | ARM64; Intel nach Supportentscheidung | Signiertes App-Bundle |
| Linux | x86-64 | Archiv, optional AppImage oder Flatpak |
| Android | ARM64; Emulatorvarianten für Tests | APK und AAB |
| iOS | ARM64; separate Simulatorvariante | Xcode-Archiv und signiertes Distributionspaket |

Betriebssystem-Mindestversionen werden nach dem Plattformprototyp verbindlich festgelegt.

### 15.1 Build-Pipeline

1. Projektkonfiguration prüfen.
2. Modulabhängigkeiten auflösen.
3. Inhalte validieren.
4. Assets konvertieren.
5. Ressourcenpakete erstellen.
6. Rust-Code kompilieren.
7. Native Host-Projekte bauen.
8. Signieren.
9. Paketieren.
10. Installations- und Starttests ausführen.

Ein Cargo-Build allein ist kein fertiger Plattformexport.

Apple-Builds benötigen eine geeignete macOS-/Xcode-Umgebung. Zertifikate, Konten und Signierschlüssel bleiben externe Voraussetzungen.

### 15.2 Mobile-Abnahmekriterien

- App-Wechsel.
- Prozessabbruch.
- Wiederaufnahme.
- Audio-Fokus.
- Safe Areas.
- Bildschirmtastatur.
- Speicherknappheit.
- Verbindungswechsel.
- Thermische Belastung.
- Lange Spielsitzungen.

Kein Kernfeature darf ausschließlich auf Desktop funktionieren.

---

## 16. Qualitätssicherung und Vollständigkeit

### 16.1 Feature-Register

Jedes Feature erhält:

- Eindeutige ID.
- Referenzeditionen.
- Regelbeschreibung.
- Abhängigkeiten.
- Implementierungsstatus.
- UI- und Editorstatus.
- Speicherverhalten.
- Netzwerkverhalten.
- Plattformnachweise.
- Testfälle.
- Bekannte Abweichungen.

### 16.2 Teststrategie

- Unit-Tests für Regeln.
- Referenztests für bekannte Abläufe.
- Property-based Tests für Zustandsinvarianten.
- Kombinationstests für Effekte.
- Replay-Vergleiche zwischen ARM64 und x86-64.
- Migrationstests.
- Netzwerk-Abbruchtests.
- Tests beschädigter Daten.
- UI- und Eingabetests.
- Tests auf realen Mobilgeräten.

### 16.3 Definition of Done

Ein Feature ist abgeschlossen, wenn:

1. Seine Regeln implementiert und dokumentiert sind.
2. Die relevanten Editionsvarianten abgedeckt sind.
3. Es im Editor ohne projektspezifischen Rust-Code nutzbar ist.
4. Standardoberflächen vorhanden sind.
5. Speichern und Wiederherstellen funktionieren.
6. Alle relevanten Eingabearten unterstützt werden.
7. Netzwerkverhalten gegebenenfalls abgesichert ist.
8. Automatisierte Tests existieren.
9. Es auf allen Zielplattformen abgenommen wurde.

---

## 17. Leistungs- und Sicherheitsziele

### 17.1 Leistungsziele

Als zu validierende Projektziele gelten:

- 60 FPS für 2D auf definierten Referenzgeräten.
- 30 FPS als mobile 3D-Baseline.
- Keine blockierenden Dateizugriffe im Renderpfad.
- Streaming größerer Weltbereiche.
- Konfigurierbare Textur- und Speicherbudgets.
- Kein Mitliefern ungenutzter Editor- oder Gameplay-Komponenten.
- Responsives UI auch während Asset-Ladevorgängen.

### 17.2 Sicherheit

- Validierung externer Pakete.
- Grenzen für Dateigrößen und Ressourcenverbrauch.
- Sichere Pfadbehandlung.
- Keine Ausführung beliebiger nativer Mod-Dateien.
- Serverseitige Eingabeprüfung.
- Authentifizierung und Transportverschlüsselung.
- Rate-Limits.
- Minimierung personenbezogener Daten.
- Trennung von Signierschlüsseln und Quellcode.

---

## 18. Vorgeschlagene Workspace-Struktur

```text
monforge/
  crates/
    domain/
    rules/
    creatures/
    battle/
    encounters/
    capture/
    evolution/
    breeding/
    world/
    inventory/
    progression/
    events/
    persistence/

    facilities/
    contests/
    activities/
    secret-bases/
    underground/
    care/
    training/

    network-protocol/
    network-client/
    trade-transactions/
    server/

    runtime-bevy/
    render-2d/
    render-3d/
    animation/
    audio/
    ui/
    input/
    platform/

  tools/
    studio/
    cli/
    content-compiler/
    compatibility-tests/

  profiles/
    editions/
    presentation/
    platforms/

  templates/
    classic-pixel/
    hybrid/
    stylized-3d/

  examples/
    starter-adventure/
    battle-laboratory/
    multiplayer-demo/

  docs/
    specifications/
    feature-register/
    authoring/
    extension-sdk/
```

Die endgültige Crate-Aufteilung folgt technischen Abhängigkeiten. Kleine Komponenten müssen nicht jeweils ein eigenes Crate erhalten.

---

## 19. Entwicklungsplan

Die vollständige Gen-1-bis-6-Abdeckung ist das Produktziel. Zwischenstände sind keine stillschweigende Reduktion dieses Umfangs.

| Phase | Ergebnis |
|---|---|
| **0 – Spezifikation** | Editionsinventar, Feature-Register und Kompatibilitätsgrenzen |
| **1 – Plattformnachweis** | Grafik, Audio, Eingabe, Speicherung und Lifecycle auf fünf Plattformen |
| **2 – Vertical Slice** | Kleine vollständige Spielregion mit Kampf, Fang und Fortschritt |
| **3 – Kernsysteme** | Verwaltung, Entwicklung, Zucht, Overworld und Events |
| **4 – Regelabdeckung** | Editionsprofile, Kampfformate und vollständige Effektmechanik |
| **5 – Kommunikation** | Tauschen, Online-Kämpfe und Referenz-Backend |
| **6 – Zusatzmodule** | Wettbewerbe, Einrichtungen, Pflege, Basen und Nebenaktivitäten |
| **7 – Präsentation** | Vollständige 2D-, Hybrid- und 3D-Produktionsworkflows |
| **8 – Stabilisierung** | Plattformparität, Migrationen, Performance und Vollständigkeitsprüfung |

3D- und Netzwerk-Risiken werden bereits früh mit Prototypen geprüft, auch wenn ihre vollständigen Workflows später entstehen.

### Erster Vertical Slice

- Eine Ortschaft.
- Eine Route.
- Ein Innenraum.
- Eigene Beispielkreaturen.
- Repräsentative Attacken und Zustände.
- Wilde Begegnungen.
- Ein Trainerkampf.
- Fang und Entwicklung.
- Team und Inventar.
- Ein vollständiger Questablauf.
- Speichern und Fortsetzen.
- Bedienung auf allen fünf Plattformen.

---

## 20. Risiken und Gegenmaßnahmen

| Risiko | Gegenmaßnahme |
|---|---|
| Unterschätzter Funktionsumfang | Editionsweises Inventar vor verbindlichen Aufwandsschätzungen |
| Sehr viele Regelinteraktionen | Explizite Effektphasen und systematische Kombinationstests |
| Mobile erst spät funktionsfähig | Reale Geräte ab dem Plattformprototyp |
| Zu frühe Universalabstraktionen | Konkrete Referenzfälle vor Generalisierung |
| Unterschiedliche Editor- und Runtime-Regeln | Gemeinsame Implementierung und Validatoren |
| Unsichere Tauschvorgänge | Persistente, idempotente Transaktionen |
| Beschädigte Spielstände | Versionierung, Backups und Migrationstests |
| Engine-Upgrades destabilisieren das Produkt | Festgeschriebene Versionen und schmale Integrationsschicht |
| Rechtliche Probleme durch Beispielinhalte | Eigenständige Demo-Ressourcen und klare Lizenztrennung |
| Unkontrollierte Kombinationen von Profilen | Abhängigkeitsprüfung und veröffentlichte Kompatibilitätsmatrix |

Das Vorhaben ist ein mehrjähriges Produktprojekt für ein interdisziplinäres Team. Eine belastbare Termin- und Budgetplanung setzt ein abgeschlossenes Feature-Inventar und erfolgreiche Plattformprototypen voraus.

---

## 21. Abnahmekriterien für Version 1.0

MonForge 1.0 wird erst als vollständig im zugesagten Umfang bezeichnet, wenn:

- Alle freigegebenen Kernfeatures des Editionsinventars implementiert sind.
- Alle fünf Zielplattformen dieselben Gameplay-Funktionen unterstützen.
- Ein vollständiges Spiel ohne Änderungen am Engine-Code erstellt werden kann.
- Sämtliche Module im Editor konfigurierbar sind.
- Regelprofile und Abweichungen dokumentiert sind.
- Tauschen und Online-Kämpfe mit dem Referenzserver funktionieren.
- Speicherstände und Migrationen getestet sind.
- Ein durchgängiger Build- und Veröffentlichungsworkflow existiert.
- Eigenständige Beispiele die wesentlichen Systeme demonstrieren.
- Performance- und Stabilitätsziele auf den Referenzgeräten nachgewiesen sind.

## 22. Schlussbild

MonForge ist keine allgemeine Engine mit einigen Pokémon-Skripten. Es ist eine spezialisierte Entwicklungsplattform mit einer vollständigen Bibliothek der Gameplay-Systeme aus Generation 1–6.

Seine entscheidenden Eigenschaften sind:

- **Vollständiger Mechanikumfang statt bloßer Erweiterungspunkte.**
- **Editionsgenaue, kombinierbare Regelprofile.**
- **Unabhängigkeit von Grafikstil und Zielplattform.**
- **Desktop und Mobile als gleichwertige Ziele.**
- **Editor, Runtime, Server und Tests als zusammengehöriges Produkt.**

Damit können Entwickler ihre Arbeit auf das konzentrieren, was ihr Spiel eigenständig macht: **Region, Kreaturen, Geschichte, Gestaltung und Spielerlebnis.**
