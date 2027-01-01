<p align="center"><img src="art/iran.svg" alt="Iran" width="92"></p>

<p align="center"><a href="README.md">English</a> &nbsp;·&nbsp; <a href="README.fa.md">فارسی</a> &nbsp;·&nbsp; <b>Deutsch</b> &nbsp;·&nbsp; <a href="README.ar.md">العربية</a></p>

<p align="center"><img src="art/banner.svg" alt="VI8" width="100%"></p>

<p align="center">
  <a href="https://github.com/miladateight/VI8/releases/latest"><img src="https://img.shields.io/github/v/release/miladateight/VI8?label=download&style=for-the-badge&labelColor=170d26&color=ff5f86" alt="Download"></a>
  <a href="https://github.com/miladateight/VI8/releases"><img src="https://img.shields.io/github/downloads/miladateight/VI8/total?label=downloads&style=for-the-badge&labelColor=170d26&color=ff7a6a" alt="Downloads"></a>
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011%20x64-ff8a4c?style=for-the-badge&labelColor=170d26&color=ff8a4c" alt="Windows 10, 11 x64">
  <img src="https://img.shields.io/badge/Rust-core-ffa24d?style=for-the-badge&labelColor=170d26&color=ffa24d" alt="Rust">
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-GPL--3.0-ffc15e?style=for-the-badge&labelColor=170d26&color=ffc15e" alt="GPL-3.0"></a>
</p>

<p align="center"><b><a href="#what">Was es kann</a> &nbsp;·&nbsp; <a href="#speed">Wie schnell</a> &nbsp;·&nbsp; <a href="#download">Download</a> &nbsp;·&nbsp; <a href="#start">Erster Start</a> &nbsp;·&nbsp; <a href="#pc">Läuft es bei mir?</a> &nbsp;·&nbsp; <a href="#how">So funktioniert es</a></b></p>

**VI8 bringt einen Xbox-Series-Titel, den du besitzt, auf deinen Windows-PC.** Es ist kein Emulator: Der Code des Titels läuft direkt auf deinem Prozessor, und VI8 antwortet an Stelle der Konsole, von der Grafik bis zu Ton, Speicher und Controllern. Es ist in Rust geschrieben und hat vor allem ein Ziel: **Bilder, die gleichmäßig kommen**.

> [!IMPORTANT]
> Hier sind keine Spieldateien, kein Spielcode, keine Inhalte und keine Spielstände. Du brauchst deine eigene Kopie des Titels. VI8 ist unabhängig von Entwickler und Publisher des Spiels.

<p align="center"><img src="art/launcher.jpg" alt="VI8" width="92%"></p>

<p align="center"><img src="art/keyboard.jpg" alt="" width="46%"> &nbsp; <img src="art/mods.jpg" alt="" width="46%"></p>

<p align="center"><img src="art/line.svg" alt="" width="100%"></p>

<a id="what"></a>

## ✨ Was es für dich tut

| | |
|---|---|
| 🎯 **Passt sich deinem PC an** | Fliegt drei Runden über die Stadt, misst und legt ein Profil für Prozessor, Karte und Speicher an |
| 🌊 **Hält die Bilder gleichmäßig** | Jedes Bild kommt im festen Takt, auch unterhalb der Bildratengrenze |
| ⚡ **Nutzt alle Kerne** | Mehrere Threads übersetzen die Zeichenbefehle gleichzeitig, so viele dein Prozessor trägt |
| 🧊 **Vermeidet Hänger** | Pipelines liegen im Speicher bereit, bevor sie gebraucht werden |
| 🧠 **Nutzt freien Speicher** | Mit 32 GB liegen Code und Daten des Titels in großen Seiten, das entlastet den Prozessor |
| 🛟 **Übersteht einen bekannten Absturz** | Der Absturz beim Sprung in ein anderes Gebiet wird abgefangen, das Spiel läuft weiter |
| 🖼️ **Modernes Upscaling** | DLSS, FSR und XeSS, in nativer Auflösung, wenn die Karte Luft hat |
| ⌨️ **Tasten wie am PC** | Jede Aktion hat ihre eigene Taste, auf einem Bild der Tastatur gezeigt und mit einem Klick geändert |
| 🧩 **Ordnung bei den Mods** | Ein Schalter für jeden Mod, Updates von der Seite seines Machers und ein Weg zurück |
| 🔄 **Hält sich aktuell** | Findet neue Versionen, prüft ihre Prüfsumme, installiert sie mit einem Klick und öffnet sich wieder |
| 🎛️ **Ein Launcher, der Spaß macht** | Jede Einstellung erklärt, Profile, Mods, Spielstände und Systemprüfung, in 15 Sprachen |

<p align="center"><img src="art/line.svg" alt="" width="100%"></p>

<a id="speed"></a>

## 🌆 Wie schnell

Bilder pro Sekunde, Ort für Ort. Die helle Zahl ist der Durchschnitt, die Zahl im Balken das langsamste Hundertstel der Bilder. Ohne erzeugte Zwischenbilder.

<p align="center"><img src="art/speed.svg" alt="FPS" width="100%"></p>

<sub>Core i5-9500, RTX 3070, 1920×1080, DLSS in nativer Auflösung, Grenze 40, volle Menschenmengen und voller Verkehr. Mittel aus acht Flügen in der Stadt und fünf an jedem anderen Ort, Dezember 2026: 8 bis 18 % mehr als das Original, abwechselnd und mit denselben Einstellungen geflogen. [Alle Zahlen](VERSIONS.md).</sub>

<p align="center"><img src="art/line.svg" alt="" width="100%"></p>

<a id="download"></a>

## 🌴 Download

| | Auf der [Release-Seite](https://github.com/miladateight/VI8/releases/latest) | |
|---|---|---|
| **Setup** | `VI8-…-Setup.exe` | Installiert nur für dich, ohne Administratorrechte |
| **Portabel** | `VI8-…-portable.zip` | Irgendwo entpacken und `VI8.exe` starten |
| **Full Mod** | `VI8-Full-Mod-…` | VI8 mit einer Auswahl guter Mods, die von selbst hineinkommen: [welche, und von wem](mods/FULL-MOD.md). Beim ersten Start kommen etwa 1,7 GB von den Seiten ihrer Macher dazu |

Die Programme sind nicht signiert, Windows fragt daher eventuell vor dem ersten Start nach. Mit `SHA256SUMS.txt` auf derselben Seite prüfst du, ob der Download vollständig ist. Ab 0.0.22 aktualisiert sich VI8 selbst.

<p align="center"><img src="art/line.svg" alt="" width="100%"></p>

<a id="start"></a>

## 🌅 Erster Start

1. **Wähle deinen Spielordner.** Alles andere ist schon an seinem Platz.
2. **Übernimm deine Spielstände** oder überspringe das.
3. **Drücke PLAY.** Der erste Start erstellt das Programm des Spiels und seine Shader auf deinem PC und dauert einmalig mehrere Minuten.
4. **Lehn dich zurück.** VI8 fliegt drei Runden, etwa zehn Minuten, und wählt Upscaler, Schärfe, Texturen, Sichtweite und Bildratengrenze nach dem, was es gemessen hat. Lass den PC solange in Ruhe.

Schritt 4 geht jederzeit noch einmal: **System → Benchmark → An diesen PC anpassen**. Das Ergebnis bekommt ein eigenes Profil, *Rückgängig* bringt deines zurück.

<p align="center"><img src="art/line.svg" alt="" width="100%"></p>

<a id="pc"></a>

## 🛣️ Läuft es auf meinem PC?

| | Nötig | Gut |
|---|---|---|
| **Karte** | NVIDIA RTX oder AMD RX 6000 und neuer | 8 GB eigener Speicher oder mehr |
| **Prozessor** | 64 Bit mit AVX2 | 6 Kerne oder mehr: In der Stadt zählt der Prozessor |
| **Speicher** | 16 GB | 32 GB |
| **Laufwerk** | SSD | NVMe |
| **System** | Windows 10 oder 11, 64 Bit | Ein aktueller Grafiktreiber |

- Karten mit 6 GB, etwa die RTX 4050, bekommen kleinere Texturen.
- AMD-Karten bekommen FSR statt DLSS. Ihre Unterstützung ist experimentell.
- Radeon-Karten vor der RX 6000, etwa die RX 580, bekommen einen eigenen Kern. **Er wurde noch nicht auf einer echten Karte erprobt**; andere berichten dort von 8 bis 18 Bildern pro Sekunde.

**Getestet auf** einem Core i5-9500 mit RTX 3070 (8 GB), 32 GB Speicher und Windows 11. Andere PCs sollten funktionieren, das ist aber noch nicht belegt: Schreib in ein [Issue](https://github.com/miladateight/VI8/issues), wie es bei dir läuft.

<p align="center"><img src="art/line.svg" alt="" width="100%"></p>

<a id="how"></a>

## 🔬 So funktioniert es

```mermaid
flowchart LR
  T["Code des Titels<br/>auf deinem Prozessor"] --> C["Aufrufe an die Konsole"]
  C --> G["Grafik: aufgeschrieben,<br/>von mehreren Threads übersetzt"]
  C --> S["Ton, Speicher, Eingabe, Spielstände"]
  G --> D["Direct3D 12"] --> U["DLSS · FSR · XeSS"] --> P["Gleichmäßiger Takt"] --> M["Dein Bildschirm"]
  classDef a fill:#221436,stroke:#ff5f86,color:#fff5f8
  class T,C,G,S,D,U,P,M a
```

- **Der Titel wird nicht emuliert.** Konsole und PC haben die gleiche Art von Prozessor, der Code läuft also, wie er ist.
- **Ein Zeichenbefehl wird nur aufgeschrieben**, wenn der Titel ihn gibt. Threads von VI8 übersetzen ihn nebenher, damit der Titel weiterarbeiten kann.
- **Shader werden einmal übersetzt**, auf der Platte behalten und vor dem Spielen bereitgemacht.
- **Der Kern wird nach dem gebaut, was er im Spiel wirklich tut**, mit einem im Spiel aufgenommenen Profil.
- **Nichts bleibt auf Verdacht.** Eine Änderung bleibt nur, wenn abwechselnd geflogene Runden zeigen, dass sie hilft. Was *nicht* half, steht ebenfalls in [LAB.md](LAB.md).

<p align="center"><img src="art/line.svg" alt="" width="100%"></p>

<a id="build"></a>

## 🛠️ Selbst bauen

Nötig sind Rust (stable, MSVC), das Windows SDK und Node.js, siehe [CONTRIBUTING.md](VI8-next/CONTRIBUTING.md). In `VI8-next/` liegt der Quellcode, in `tools/` die Messwerkzeuge, in `rejected/` Ideen, die nicht halfen. Der Kern:

```powershell
cargo build --release --locked -p vi8-runtime --bin vi8-runtime --target x86_64-pc-windows-msvc
```

<p align="center"><img src="art/line.svg" alt="" width="100%"></p>

<a id="thanks"></a>

## 🌙 Lizenz und Dank

GNU General Public License v3, siehe [LICENSE](LICENSE). VI8 ist ein Fork von [VODKA](https://vodka.build/) 0.9.2 von **skuza** und Mitwirkenden, verändert seit Dezember 2026; jede Änderung steht im Verlauf dieses Repositorys. Alle, deren Arbeit darin steckt: [CREDITS.md](CREDITS.md). Danke an sie, an alle, die zuvor an `larp` gearbeitet haben, und an das VIrage-Team für den Benchmark.
