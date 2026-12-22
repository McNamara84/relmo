# RELMO

RELMO ist die Portierung des Metadaten-Editors [ELMO](https://github.com/McNamara84/elmo) nach Rust. Oberfläche und Server entstehen mit [Dioxus](https://dioxuslabs.com) und [Axum](https://github.com/tokio-rs/axum). Der Funktionsumfang soll am Ende dem von ELMO entsprechen.

**Stand:** technischer Prototyp (Etappe 0). Er zeigt Autorenkarten, Thesaurusbaum, Google Maps und den Betrieb unter einem Unterpfad. Eingaben werden weder gespeichert noch versendet.

## Ausprobieren mit Docker

```sh
cp .env.example .env      # Google-Maps-Schlüssel eintragen, sonst fehlt nur die Karte
docker compose up --build
```

RELMO läuft dann unter <http://localhost:8080/relmo/>. Der erste Build dauert einige Minuten.

## Entwickeln

Nötig sind [Rust](https://rustup.rs) (die Version steht in `rust-toolchain.toml` und wird von selbst geladen) und Node.js (Version in `.nvmrc`).

```sh
npm ci
npm run build -- --dev    # nennt beim ersten Mal den Befehl, der wasm-bindgen installiert
RELMO_BASE_PATH=/relmo cargo run --package relmo-server
```

Ohne `--dev` entsteht die kleine, optimierte Fassung für den Betrieb.

### Tests

```sh
cargo test --workspace --exclude relmo-web    # Fachregeln und Server
npx playwright install chromium firefox webkit
npm run test:e2e                              # im Browser, nach "npm run build"
```

Die Browsertests ersetzen Google Maps durch ein Gegenstück (`tests/e2e/google-maps-stub.js`). Sie brauchen deshalb keinen Schlüssel, sagen aber nichts über Googles eigenes Verhalten aus.

## Aufbau

| Ordner | Inhalt |
| --- | --- |
| `crates/relmo-core` | Datenmodell und Regeln, ohne Bezug zu Browser oder Server |
| `crates/relmo-web` | Oberfläche, läuft als WebAssembly im Browser |
| `crates/relmo-server` | Webserver |
| `lang` | Übersetzungen aus ELMO, neue Texte unter `relmo`. Jede weitere Datei erscheint im Sprachmenü. |
| `data/thesauri` | Vokabulare im Format von ELMO |
| `static` | Logos und Symbole |
| `docs` | [Abweichungen von ELMO](docs/abweichungen.md), [Betrieb unter einem Unterpfad](docs/unterpfad.md) |

## Einstellungen

| Variable | Bedeutung | Vorgabe |
| --- | --- | --- |
| `RELMO_BASE_PATH` | Pfad der Instanz, zum Beispiel `/relmo-msl`. Ohne Angabe gilt `X-Forwarded-Prefix` des Proxys. | leer |
| `RELMO_VARIANT` | `standard`, `msl`, `igsn` oder `gem`. Im Prototyp ändert sich nur die Kennzeichnung im Kopf. | `standard` |
| `INSTANCE_TITLE` | Titel in Kopf und Browser-Tab | `RELMO – GFZ Metadata Editor` |
| `GOOGLE_MAPS_API_KEY` | Schlüssel für Google Maps. Er steht lesbar in der Seite und muss bei Google auf die eigenen Adressen beschränkt sein. | leer |
| `GOOGLE_MAPS_MAP_ID` | Karten-ID für die Markierungen. Ohne Angabe gilt Googles Test-ID, die nicht für den Betrieb gedacht ist. | leer |
| `RELMO_LISTEN` | Adresse und Port | `127.0.0.1:8080` |
| `RELMO_WEB_DIR`, `RELMO_LANG_DIR`, `RELMO_DATA_DIR` | Ordner mit Oberfläche, Übersetzungen und Vokabularen | `dist`, `lang`, `data` |

## Lizenz

GPL-3.0, siehe [LICENSE](LICENSE). Die Schrift Source Sans 3 steht unter der SIL Open Font License, die Symbole von [Lucide](https://lucide.dev) unter der ISC-Lizenz.
