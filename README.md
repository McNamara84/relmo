# RELMO

RELMO is the port of the metadata editor [ELMO](https://github.com/McNamara84/elmo) to Rust. User interface and server are built with [Dioxus](https://dioxuslabs.com) and [Axum](https://github.com/tokio-rs/axum). In the end it should offer the same functions as ELMO.

**Status:** all three editions are complete: the form with all its sections, drafts, saving, loading, submitting, help and guide. A beta test comes next.

| Edition | For | What is different |
| --- | --- | --- |
| `standard` | research data of all kinds | |
| `msl` | [EPOS Multi-Scale Laboratories](https://epos-msl.uu.nl/) | additionally the originating laboratories and the MSL vocabularies, a list of resource types of its own, two free keywords from the start |
| `gem` | gravity field models for [ICGEM](https://icgem.gfz.de/) | additionally the properties of the model and its data sources, which a `.gfc` file can fill in partly, but no coverage. The XML file is the one that ICGEM needs. |

## Try it with Docker

```sh
cp .env.example .env      # works as it is, but without a Google Maps key there is no map
docker compose up --build
```

RELMO then runs at <http://localhost:8080/relmo/>. The first build takes a few minutes. Without ERNIE and a mail server you can fill in, save and load datasets, but not submit them.

## Stage

Every merge into `main` that passes the tests runs a few minutes later at <https://env.rz-vm182.gfz.de/relmo/>, [`/relmo-msl/`](https://env.rz-vm182.gfz.de/relmo-msl/) and [`/relmo-gem/`](https://env.rz-vm182.gfz.de/relmo-gem/). [Stage](docs/deployment.md) describes how that works and how to set it up in Portainer.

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

Some of the tests in `crates/relmo-core/tests/elmo` compare RELMO with files that the real ELMO has written. [tools/elmo-reference](tools/elmo-reference/README.md) describes how to add a case. They also check the DataCite files against the official schema if `xmllint` is installed (package `libxml2-utils`). The schema of ICGEM belongs to [another repository](https://github.com/Daetha/ICGEMxsd) that has no license. `scripts/icgem-schema.sh` fetches it and describes how to check the files about gravity field models with it. `scripts/iso-schema.sh` does the same for the schema of ISO 19139.

`crates/relmo-server/tests/contract.rs` does the same for the API: it sends more than 300 requests and compares the answers with those that ELMO gave. [tools/elmo-contract](tools/elmo-contract/README.md) describes how to record them. The tests need no access to other services and send no mail.

The browser tests replace all other services: `tests/e2e/ernie.mjs` answers for ERNIE, `tests/e2e/google-maps-stub.js` for Google Maps, and `tests/e2e/helpers.mjs` for ORCID, ROR, Crossref and DataCite. They therefore need no keys, but say nothing about how the real services behave. Every view is checked with [axe](https://github.com/dequelabs/axe-core) in light and dark mode.

## Structure

| Folder | Content |
| --- | --- |
| `crates/relmo-core` | Data model and rules, independent of browser and server |
| `crates/relmo-web` | User interface, runs as WebAssembly in the browser |
| `crates/relmo-server` | Web server with ELMO's API |
| `lang` | Translations from ELMO, new texts under `relmo`. Every further file appears in the language menu. |
| `data/thesauri` | Vocabularies in the format of ELMO |
| `storage` | Appears when the server runs: drafts, submissions and lists of other services |
| `static` | Logos, icons, guide, privacy policy and changelog |
| `tools` | Make the real ELMO write the [files](tools/elmo-reference/README.md) and [answers](tools/elmo-contract/README.md) that the tests compare with |
| `docs` | [Deviations from ELMO](docs/deviations-from-elmo.md), [Running under a subpath](docs/subpath.md), [The server and its files](docs/server.md), [Stage](docs/deployment.md) |

## Settings

RELMO understands the names that ELMO uses in its compose files. A value that makes no sense stops the start with a message.

| Variable | Meaning | Default |
| --- | --- | --- |
| `RELMO_BASE_PATH` | Path of the instance, for example `/relmo-msl`. If empty, the proxy's `X-Forwarded-Prefix` applies. | empty |
| `RELMO_VARIANT` | `standard`, `msl` or `gem`. If empty, ELMO's switches `SHOW_MSL_MODE` and `SHOW_GGMS_PROPERTIES` decide. | `standard` |
| `INSTANCE_TITLE` | Title in the header and the browser tab | `RELMO – GFZ Metadata Editor` |
| `RELMO_GEM_URL` | Not for `gem`: address of the edition `gem`, for example `/relmo-gem/`. Whoever loads a file for ICGEM gets a link to it. | empty, the message then has no link |
| `GOOGLE_MAPS_API_KEY` | Key for Google Maps. It is readable in the page and has to be restricted to your own addresses at Google. | empty |
| `GOOGLE_MAPS_MAP_ID` | Map ID for the markers. If empty, Google's test ID applies, which is not meant for production. | empty |
| `TZ` | Time zone for the dates in files and mails | that of the system |
| `RUST_LOG` | How much the log says, for example `warn` or `relmo_server=debug` | `info` |

**Other services**

| Variable | Meaning | Default |
| --- | --- | --- |
| `ERNIE_URL`, `ERNIE_API_KEY` | Where vocabularies and licenses come from. Without both, the lists of ELMO's installation apply, and nothing can be submitted, because nobody knows which licenses are allowed. | empty |
| `ELMO_API_KEY` | Whoever sends this in the header `X-API-Key` can export submissions and update lists. If empty, nobody can. | empty |
| `TIMEZONE_API_KEY` | Key of [TimeZoneDB](https://timezonedb.com) for updating the time zones | empty |
| `DATACITE_JSONLD_CONTEXT_URL` | `@context` in the JSON-LD files | DataCite's stage address, as in ELMO |

**Submitting and mail**

| Variable | Meaning | Default |
| --- | --- | --- |
| `XML_SUBMIT_ADDRESS` | Curators who receive the submissions | empty, submitting then fails |
| `FEEDBACK_ADDRESS` | Who receives the feedback | empty, feedback is then only kept as a file |
| `CONTACT_ADDRESS_REPOSITORY` | Contact in the ISO files and in messages to researchers | `datapub@gfz.de` |
| `SMTP_HOST`, `SMTP_PORT` | Mail server | empty, `465` |
| `SMTP_SECURE` | `ssl` encrypts from the start, `tls` uses STARTTLS and refuses to go on without it, empty does not encrypt | empty |
| `SMTP_AUTH`, `SMTP_USER`, `SMTP_PASSWORD` | Whether and how to log in to the mail server | `false` |
| `SMTP_SENDER` | Address of the sender | needed with `SMTP_HOST` |
| `SIMULATE_EMAIL` | `true` only writes to the log that there would have been a mail | `false` |
| `SHOW_CONTACT_INSTITUTION` | Whether an institution can be the contact person | `false` |
| `ICGEM_SUBMIT_ADDRESS` | Only `gem`: who receives each model with the file for ICGEM | `icgem@gfz.de` |
| `ICGEM_UPLOAD_URL` | Only `gem`: where ICGEM uploads the model, a link in that mail | `https://icgem.gfz.de/upload` |
| `SEND_RESEARCHER_CONFIRMATION_EMAIL` | Only `gem`: whether the contact persons receive a confirmation. The other editions always send one. | `true` |
| `FUNDER_PID` | `CFID` offers funders with their Crossref Funder ID, `ROR` with their ROR ID | `CFID` |

**Protection against bots**

| Variable | Meaning | Default |
| --- | --- | --- |
| `SUBMIT_RATE_LIMIT`, `FEEDBACK_MAX_SUBMISSIONS` | How often a visitor can submit and send feedback | `30`, `3` |
| `RATE_LIMIT_TIME_WINDOW` | in this many seconds | `3600` |
| `SUBMIT_MIN_INTERACTION_SECONDS`, `FEEDBACK_MIN_INTERACTION_SECONDS` | Seconds that nobody can be faster than | `3`, `2` |

**Files and addresses**

| Variable | Meaning | Default |
| --- | --- | --- |
| `RELMO_LISTEN` | Address and port | `127.0.0.1:8080` |
| `RELMO_STORAGE_DIR` | Everything that has to outlive a restart, see [The server and its files](docs/server.md) | `storage` |
| `RELMO_CACHE_DIR` | Lists of other services. Several instances can share this folder. | `cache` in the storage folder |
| `RELMO_FETCH_LISTS` | Whether to download the lists of organisations, funders and time zones at the start if they are missing | `true` |
| `ELMO_DRAFT_STORAGE` | Drafts | `drafts` in the storage folder |
| `ELMO_DRAFT_RETENTION_DAYS` | Days after which a draft is deleted, `0` keeps them | `30` |
| `RELMO_WEB_DIR`, `RELMO_LANG_DIR`, `RELMO_DATA_DIR` | Folders with the user interface, translations and vocabularies | `dist`, `lang`, `data` |

## License

GPL-3.0, see [LICENSE](LICENSE). Parts taken over from ELMO were first published under the MIT License, see [NOTICE.md](NOTICE.md). The font Source Sans 3 is licensed under the SIL Open Font License, the icons from [Lucide](https://lucide.dev) under the ISC License.
