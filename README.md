# RELMO

RELMO is the port of the metadata editor [ELMO](https://github.com/McNamara84/elmo) to Rust. User interface and server are built with [Dioxus](https://dioxuslabs.com) and [Axum](https://github.com/tokio-rs/axum). In the end it should offer the same functions as ELMO.

**Status:** technical prototype of the form (phase 0) and the complete domain core (phase 1): data model, rules for submitting, and reading and writing DataCite 4.7, ISO 19115 and JSON-LD. Server and form do not use the core yet, so nothing you enter is saved or sent.

## Try it with Docker

```sh
cp .env.example .env      # enter the Google Maps key, without it only the map is missing
docker compose up --build
```

RELMO then runs at <http://localhost:8080/relmo/>. The first build takes a few minutes.

## Development

You need [Rust](https://rustup.rs) (`rust-toolchain.toml` names the version, which is downloaded automatically) and Node.js (version in `.nvmrc`).

```sh
npm ci
npm run build -- --dev    # the first time, it names the command that installs wasm-bindgen
RELMO_BASE_PATH=/relmo cargo run --package relmo-server
```

Without `--dev` you get the small, optimised build for production.

### Tests

```sh
cargo test --workspace --exclude relmo-web    # domain rules and server
npx playwright install chromium firefox webkit
npm run test:e2e                              # in the browser, after "npm run build"
```

Some of the tests in `crates/relmo-core/tests/elmo` compare RELMO with files that the real ELMO has written. [tools/elmo-reference](tools/elmo-reference/README.md) describes how to add a case. They also check the DataCite files against the official schema if `xmllint` is installed (package `libxml2-utils`).

The browser tests replace Google Maps with a stub (`tests/e2e/google-maps-stub.js`). They therefore need no key, but say nothing about how Google's own code behaves.

## Structure

| Folder | Content |
| --- | --- |
| `crates/relmo-core` | Data model and rules, independent of browser and server |
| `crates/relmo-web` | User interface, runs as WebAssembly in the browser |
| `crates/relmo-server` | Web server |
| `lang` | Translations from ELMO, new texts under `relmo`. Every further file appears in the language menu. |
| `data/thesauri` | Vocabularies in the format of ELMO |
| `static` | Logos and icons |
| `tools/elmo-reference` | Writes the files of ELMO that the tests compare with |
| `docs` | [Deviations from ELMO](docs/deviations-from-elmo.md), [Running under a subpath](docs/subpath.md) |

## Settings

| Variable | Meaning | Default |
| --- | --- | --- |
| `RELMO_BASE_PATH` | Path of the instance, for example `/relmo-msl`. If empty, the proxy's `X-Forwarded-Prefix` applies. | empty |
| `RELMO_VARIANT` | `standard`, `msl`, `igsn` or `gem`. In the prototype this only changes the label in the header. | `standard` |
| `INSTANCE_TITLE` | Title in the header and the browser tab | `RELMO – GFZ Metadata Editor` |
| `GOOGLE_MAPS_API_KEY` | Key for Google Maps. It is readable in the page and has to be restricted to your own addresses at Google. | empty |
| `GOOGLE_MAPS_MAP_ID` | Map ID for the markers. If empty, Google's test ID applies, which is not meant for production. | empty |
| `RELMO_LISTEN` | Address and port | `127.0.0.1:8080` |
| `RELMO_WEB_DIR`, `RELMO_LANG_DIR`, `RELMO_DATA_DIR` | Folders with the user interface, translations and vocabularies | `dist`, `lang`, `data` |

## License

GPL-3.0, see [LICENSE](LICENSE). The font Source Sans 3 is licensed under the SIL Open Font License, the icons from [Lucide](https://lucide.dev) under the ISC License.
