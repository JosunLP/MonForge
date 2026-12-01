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

Da Runtime, Studio und Plattformprototyp (Phase 1) noch nicht existieren,
kann aktuell **kein** Feature den Status `fertig` erreichen.

## Kern (Phase 0–2)

| ID | Feature | Konzept | Logik | Tests | Speicherbar | Bekannte Abweichungen / offen |
|---|---|---|---|---|---|---|
| CORE-RNG | Deterministischer, serialisierbarer Zufall (PCG32) | §5.2 | Logik | Referenzsequenz, Serialisierung | ja | — |
| CORE-ID | Stabile, namensraumbasierte Content-IDs | §14.3 | Logik | ja | ja | Ersatz-/Migrationsregeln für entfernte Inhalte fehlen |
| RULE-PROFILE | Editionsbasierte Regelprofile (14 Editionen) + Kompatibilitätsmodi | §7.1, §7.2 | teilweise | ja | ja | `historic-extended` aktiviert noch keine Eigenheiten |
| RULE-TYPES | Typentabellen Gen 1 / Gen 2–5 / Gen 6 | §8.3 | Logik | ja | — | — |
| RULE-STATS | Werteberechnung DV/StatExp (Gen 1–2), IV/EV/Wesen (Gen 3+) | §8.1 | Logik | Referenzbeispiele Gen 1/2 und Gen 3 | — | Gen 1 nutzt `sp_attack` als gemeinsamen Spezial-Wert |
| RULE-DMG | Schadensformeln Gen 1–2, 3–4, 5–6 inkl. Rundung | §8.3 | teilweise | ja | — | Wetter/Items/Fähigkeiten als Modifikatoren noch nicht angebunden; Gen-1-Volltreffer-Formel vereinfacht |
| RULE-EXP | Sechs Wachstumskurven, EP-Ausbeute (flach, Gen 5 skaliert) | §8.1 | teilweise | ja | ja | Gen-5-Skalierung über Festkomma-Wurzel angenähert; Glücks-Ei/Tausch-Bonus fehlen |
| CAP-34 | Fangformel Gen 3–4 (für Gen 3–6 verwendet) | §8.6 | teilweise | statistisch | — | Gen 1/2 liefern `Unsupported`; Gen-5-Gras-Modifikator und kritische Fänge fehlen |
| EVO-LEVEL | Level-Entwicklung | §8.8 | teilweise | ja | ja | alle übrigen Auslöser offen |
| BTL-SINGLE | Einzelkampf (wild, Trainer) | §8.2 | teilweise | Integration, Determinismus | ja (laufender Kampf) | Doppel-/Multi-/Dreifach-/Rotations-/Horden-/Himmels-/Umkehrkämpfe offen |
| BTL-ORDER | Priorität, Initiative, Gleichstand | §8.3 | Logik | ja | — | Wechsel-Priorität vor Attacken, Flucht vor Wechsel |
| BTL-ACC | Genauigkeit/Ausweichen mit Stufen | §8.3 | teilweise | indirekt | — | Gen-1-1/256-Fehlschlag (historische Eigenheit) nicht aktiviert |
| BTL-CRIT | Volltreffer je Generation | §8.3 | teilweise | indirekt | — | Gen 1 nutzt aktuellen statt Basis-Initiativwert |
| BTL-STATUS | Brand, Gift, schweres Gift, Paralyse, Schlaf, Frost | §8.3 | teilweise | ja | ja | temporäre Zustände (Verwirrung, Anziehung, …) offen |
| BTL-STAGE | Statusstufen inkl. Volltreffer-Ignorieren | §8.3 | Logik | ja | ja | — |
| BTL-EFFECT | Effektbausteine: Werte, Status, Absorption, Rückstoß, Heilung, Mehrfachtreffer, Zurückschrecken, hohe Volltrefferquote | §8.4 | teilweise | ja | — | Feld-, Item-, Form- und Positionseffekte offen; Effektphasen noch implizit |
| BTL-SWITCH | Wechsel, Ersatz nach Kampfunfähigkeit | §8.3 | teilweise | ja | ja | Zwangswechsel offen |
| BTL-FLEE | Flucht aus wilden Kämpfen | §8.3 | teilweise | — | — | Formel Gen 3+ für alle Generationen |
| BTL-STRUGGLE | Verzweifler bei leeren AP | §8.3 | Logik | — | — | — |
| BTL-EXP | EP-Verteilung, Levelaufstieg, Attackenlernen | §8.3 | teilweise | ja | ja | Auswahl-Dialog bei 4 bekannten Attacken liegt bei der UI (Event `MoveNotLearned`) |
| AI-BASIC | Zufalls- und Greedy-KI, Ersatzwahl, Bewertungsliste für Diagnose | §8.5 | teilweise | ja | — | Wechsel-, Item-, Partnerstrategien offen |
| CNT-PACK | JSON-Content (Arten, Attacken) mit Validierung | §6.3, §14 | teilweise | ja | — | Items, Trainer, Begegnungen, Karten offen |
| CNT-PROJECT | `monforge.toml` mit Profil-/Feature-/Plattformprüfung | §7.4 | teilweise | ja | — | Modulabhängigkeiten über Features hinaus offen |
| SAVE-CORE | Versionierte Speicherstände, Prüfsumme, atomares Schreiben, Backup, Migrationen | §13 | teilweise | ja | — | regelmäßige Checkpoints und Event-Ausführungsposition offen |
| CLI-BASE | `monforge profiles/validate/new/battle` | §4 | teilweise | manuell | — | Build-Pipeline (§15.1) offen |

## Noch nicht begonnen

Overworld (§8.10), Begegnungen (§8.7), Zucht (§8.9), Weltfortschritt/Events
(§8.11, §10), Inventar/Verwaltung (§8.12), alle Zusatzmodule (§9),
Multiplayer/Server (§11), Runtime/Rendering/Audio/UI/Eingabe (§12),
MonForge Studio (§14.1), Plattform-Builds (§15).
