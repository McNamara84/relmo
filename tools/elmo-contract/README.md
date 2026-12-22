# Answers from ELMO's API

`record.mjs` sends requests to the real ELMO and writes down what it answers. `crates/relmo-server/tests/contract.rs` sends the same requests to RELMO and compares. You only need this tool to add requests or to move to a newer ELMO.

| File in `crates/relmo-server/tests/contract` | Content |
| --- | --- |
| `scenarios.json` | the requests, in groups that each start with a fresh installation |
| `answers` | status, headers and body of ELMO's answers, unchanged |
| `upstream.json` | what ERNIE, DataCite, Crossref, Zenodo, TimeZoneDB and GitHub answer. Both ELMO and RELMO ask a stand-in, so no request leaves the computer. The archive of ROR contains the CSV file that ELMO reads and the JSON file that RELMO reads. |
| `affiliations.json`, `keywords.json` | a small list of organisations and the keywords of ELMO's test data |

## Steps of a scenario

Besides requests (`path`, `method`, `json`, `key`, `session`), there are steps that change the world: `{"upstream": "down"}` lets the other services fail, and `{"age": 90000}` makes everything that came from ERNIE that many seconds older. `"capture": "first"` remembers the `id` of an answer for later addresses such as `/drafts/{first}`.

## Run

Prepare ELMO and the database as described for the [reference files](../elmo-reference/README.md#prepare). **The script empties the database** and therefore accepts no other name than `elmo_reference`. It works in a copy of ELMO and deletes it afterwards.

```sh
DB_HOST=127.0.0.1 DB_USER=elmo DB_PASSWORD=elmo DB_NAME=elmo_reference \
  node tools/elmo-contract/record.mjs /tmp/elmo-ref
cargo test --package relmo-server --test contract
```

Names of scenarios at the end limit the run to these.

A difference that is intended belongs into the function `allow` in `contract.rs` and into [docs/deviations-from-elmo.md](../../docs/deviations-from-elmo.md).
