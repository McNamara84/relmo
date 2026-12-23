# The server and its files

`relmo-server` delivers the form and offers the API of ELMO under `/api/v2`, so that ERNIE and scripts of the curators can use RELMO without a change. The settings are in the [README](../README.md#settings).

## Files instead of a database

| In the storage folder | Content | Kept |
| --- | --- | --- |
| `drafts/<session>/<draft>.json` | Drafts. Only the browser that saved a draft can open it. | `ELMO_DRAFT_RETENTION_DAYS` after the last change |
| `submissions/<number>.json` | Submitted datasets, in case a mail gets lost. The curators work with the files in the mail. | 30 days |
| `last-submission` | The last number that was given to a submission | forever |
| `keywords.json` | Free keywords that somebody has used, see below | forever |
| `feedback/` | Feedback that could not be sent | until somebody deletes it |
| `cache/` | Lists of other services. Can be deleted at any time while the server is stopped. | until the next update |

Drafts and submissions contain names and email addresses. The folder therefore must not be reachable from the web, and only the server and administrators should be able to read it.

The server writes every file completely or not at all, and it does not start if it cannot write. Each instance needs a storage folder of its own. Several instances can share the cache with `RELMO_CACHE_DIR`.

### With Docker

The image runs as the user `nonroot` (65532) and needs no other place to write than `/relmo/storage`. A new Docker volume gets the right owner by itself. A folder of the host has to belong to this user:

```sh
sudo chown 65532:65532 /srv/relmo/storage
```

### Curating keywords

The form suggests the keywords in `keywords.json`. RELMO adds those of new submissions with `"curated": false`. To approve a keyword, set this to `true`; to refuse it, delete the entry. The change applies immediately. ELMO's table `Free_Keywords` can be taken over in the same form:

```json
[
  { "keyword": "seismic noise", "curated": true }
]
```

## Lists of other services

| List | Source | Updated by |
| --- | --- | --- |
| Vocabularies, licenses and GCMD, ICS and GEMET thesauri | ERNIE | after 24 hours, or `POST /api/v2/admin/cache/refresh` |
| Organisations (ROR) | ERNIE, or the data dump of ROR at Zenodo if ERNIE does not have them | after 24 hours, or `GET /api/v2/update/ror` |
| Funders | Crossref | `GET /api/v2/update/crossref` |
| Time zones | TimeZoneDB, needs `TIMEZONE_API_KEY` | `GET /api/v2/update/timezones` |
| MSL vocabularies | GitHub of Utrecht University | `GET /api/v2/update/vocabs/msl` fetches the latest version. When RELMO starts and brings a later version along, that one replaces the fetched one. |

All these addresses need the header `X-API-Key` with the value of `ELMO_API_KEY`. RELMO downloads the lists of organisations, funders and time zones in the background if they are missing. This takes a few minutes. `RELMO_FETCH_LISTS=false` switches this off, together with the daily update of the organisations.

If ERNIE does not answer, the last known lists apply, and after that those of ELMO's installation (`crates/relmo-server/src/seeds.json`). Licenses are the exception: they are only accepted if ERNIE has confirmed them, as in ELMO.

## Exporting a submission

`GET /api/v2/dataset/export/<number>/<format>` with the formats `all`, `datacite`, `iso` and `jsonld`, with `/download` at the end as a file. For a gravity field model, `GET /api/v2/dataset/icgem_export/<number>` returns the file for ICGEM. In ELMO anybody can read all submissions this way, including the email addresses of the contacts. RELMO asks for the API key.

## Addresses for the form

The form uses four more addresses that are not part of ELMO's API and can change at any time. `crates/relmo-core/src/submission.rs` describes what they send and receive.

| Address | Purpose |
| --- | --- |
| `GET /api/form/start` | Token against forged requests, and what the form needs to write files itself |
| `POST /api/form/submit` | Checks a dataset again, saves it and sends the mails |
| `POST /api/form/feedback` | Sends feedback |
| `POST /api/form/event` | Writes to the log how the form is used, without saying by whom |

Submissions and feedback are protected as in ELMO: a token that belongs to the session, a field that only bots fill in, a shortest time and a highest number of requests. The session is a cookie `relmo_session` that JavaScript cannot read. It is only valid for the path of the instance and, behind HTTPS, only sent encrypted (`X-Forwarded-Proto`). Sessions and counters are in memory, so a restart forgets them. Drafts stay available.
