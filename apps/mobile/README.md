# MonForge Mobile (Android, iOS)

Gemeinsamer Einstiegspunkt der Runtime für Android und iOS. Spiellogik,
Bedienoberfläche, Audio und Speichern sind identisch mit dem Desktop-Build
(`crates/runtime-bevy`); die Inhalte des Beispielprojekts sind eingebettet.

| Plattform | Artefakt | Status |
|---|---|---|
| Android | `libmonforge_mobile.so` (arm64-v8a, x86_64) für eine `NativeActivity` | Baut in CI; APK-Paketierung und Gerätetest offen |
| iOS | `libmonforge_mobile.a` (Gerät, Simulator) mit Einstieg `main_rs()` | Baut in CI; Xcode-Projekt und Gerätetest offen |

## Android

Voraussetzungen: Android NDK, `cargo install cargo-ndk`,
`rustup target add aarch64-linux-android x86_64-linux-android`.

```bash
cargo ndk -t arm64-v8a -t x86_64 --platform 26 -o apps/mobile/android/jniLibs build -p monforge-mobile --release
```

Die Bibliothek wird von einer `android.app.NativeActivity` geladen
(`android.app.lib_name = monforge_mobile`). Paketierung mit `cargo-apk` nutzt
die Metadaten in `Cargo.toml`:

```bash
cargo apk run -p monforge-mobile --lib
```

Spielstände liegen im internen App-Speicher (`internal_data_path`). Beim
Wechsel in den Hintergrund (`AppLifecycle::WillSuspend`) wird gespeichert und
die Musik pausiert; ein vom System beendeter Prozess setzt einen laufenden
Kampf beim nächsten Start exakt fort.

## iOS

Voraussetzungen: macOS mit Xcode,
`rustup target add aarch64-apple-ios aarch64-apple-ios-sim`.

```bash
cargo build -p monforge-mobile --release --target aarch64-apple-ios
```

Die statische Bibliothek wird in ein Xcode-Projekt gelinkt, dessen `main.m`
die exportierte Funktion `main_rs()` aufruft. Benötigte Frameworks:
`Metal`, `UIKit`, `AudioToolbox`, `AVFoundation`, `GameController`,
`Security`. Spielstände liegen unter `~/Library/Application Support`.
