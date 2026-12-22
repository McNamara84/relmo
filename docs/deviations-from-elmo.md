# Deviations from ELMO

RELMO should be able to do the same as ELMO. This page lists where it behaves differently on purpose. It is compared with ELMO's branch `dev` (64dc6cb).

## User interface

### Entering data

| Area | ELMO | RELMO | Reason |
| --- | --- | --- | --- |
| Map, "Cancel" | clears the coordinates of the row | leaves them unchanged | "Cancel" should not delete anything. There is a separate button for clearing. |
| Map, drawing | writes to the form immediately | only writes on "Accept" | same reason |
| Map, tools | point (default) and rectangle | additionally "Move" as the default | On a phone, every tap would set a point otherwise. |
| Map, use without a mouse | only zoom with the keyboard | "Point at map centre" and "Use visible area" | WCAG 2.2, criterion 2.1.1 |
| Coordinates from the map | up to 15 decimal places | 6 decimal places (about 10 cm) | More digits suggest a precision that a click does not have. |
| Time zone | a list of zones with a fixed offset from UTC | the zones that the browser knows, with the offset on the entered date | In summer, `Europe/Berlin` is UTC+02:00 (ELMO issue 1362). |
| Email address | ending of 2 to 4 letters | longer endings as well | Addresses such as `name@institute.science` are valid. |
| Order of authors, contributors and related works | dragging, for some also buttons | dragging, buttons and arrow keys on the handle, the new position is announced | WCAG 2.2, criterion 2.5.7 |
| Affiliations from ORCID | replace the entered ones, even if ORCID has none | only replace them if ORCID has some | Nothing should get lost. |
| Thesaurus, search | searches for the input as a whole | from 2 characters, the words may be in a different order | "rock igneous" finds "igneous rock". |
| Related work, type | is checked against ERNIE's patterns | same, but types from a file that ERNIE does not offer are kept and not checked | Loading and saving a file should not change it. |
| MSL, laboratories | one row with a list for each laboratory | one list that can be searched by name, affiliation and domain, for any number of laboratories | |
| MSL, vocabularies | two trees below each other | one tree with two headings | The arrow keys reach all of them. |
| Messages below fields | appear at different moments | appear when somebody has left the field or tried to submit | It is irritating to read about a mistake while still typing. |

### Editions

| Area | ELMO | RELMO | Reason |
| --- | --- | --- | --- |
| Edition for IGSN | exists | does not exist | ELMO does not develop it any further. An IGSN as the identifier of a related work is still possible. |
| GEM, coverage | The release 2.2.2 leaves out the spatial and temporal coverage. On `dev`, the switch for that is no longer in the compose file, but the tests still expect a form without it. | leaves this section out | Models are global, and temporal models have a period of their own. |
| A file from another edition | everything that this edition has no field for is lost without a message | the form also shows the sections that the file needs, until it is cleared | Nothing should get lost, and nobody should submit what they cannot see. |
| Laboratories in a file that are not in ERNIE's list | leave an empty row | stay as they are in the file | same reason |

### Gravity field models

| Area | ELMO | RELMO | Reason |
| --- | --- | --- | --- |
| Language of the page | always English | English, German or French, the metadata are still in English | |
| Resource type | has to be chosen from a list with one entry | is chosen from the start | |
| Radius | the label says "in km" | "in metres" | ICGEM's schema and all model files use metres. |
| Other temporal resolutions | a check box shows a second field | "Other" is an entry of the list | |
| Header of a model file | empties the fields that it does not mention | leaves them unchanged | Nothing should get lost. |
| Details of a data source | the first entry applies until somebody chooses another one | have to be chosen | Otherwise a wrong detail can go unnoticed. |
| Data source that nobody has filled in | becomes a satellite without a name in the file | is left out | |

### Saving, loading and submitting

| Area | ELMO | RELMO | Reason |
| --- | --- | --- | --- |
| Something is missing | a dialog says so, the fields are red | the dialog also lists the fields, and choosing one leads there | WCAG 2.2, criteria 3.3.1 and 3.3.3 |
| Files | are written by the server | are written in the browser | It also works while the server is away. |
| Clearing the form | leaves the draft on the server until the next change | deletes the draft | Otherwise the cleared data would come back on the next visit. |
| Restoring a draft | Escape closes the question without a decision | needs a decision | The next change would overwrite the draft. |
| File for the data upload | setting `DATA_UPLOAD_URL`, which is switched off | does not exist | |

### Everything else

| Area | ELMO | RELMO | Reason |
| --- | --- | --- | --- |
| Guide | a page of its own with a design of its own | has the design and the menus of the form | |
| Changelog | contains ELMO's history | starts with RELMO's first version | ELMO's changelog stays available in its repository. |
| Links to ELMO's pages | `doc/help.php`, `doc/privacy-policy.html` | `guide`, `privacy` | |
| Browser storage | keys such as `userLanguage` | keys start with `relmo.` | ELMO and RELMO run on the same host during the beta test. |

## Files

RELMO writes the same DataCite, ISO and JSON-LD as ELMO. `crates/relmo-core/tests/elmo` proves this with 22 datasets: the real ELMO has saved them and written the files, RELMO writes them again, and every difference that is not in `tests/elmo/deviations` makes the tests fail. These are the differences.

### Mistakes of ELMO that RELMO does not repeat

| Area | ELMO | RELMO |
| --- | --- | --- |
| Funder identifier, saving | keeps only the last ten digits. `501100001659` (DFG) becomes `https://doi.org/10.13039/1100001659`, which is not the DOI of the DFG. This affects every funder whose number starts with `501100`, 16,083 of the 44,529 in ELMO's list. | writes the complete number |
| Funder identifier, loading and saving again | `100000001` becomes `9100000001` | keeps the number. Shortened numbers in existing files are repaired while loading. |
| Funder identifiers that are not from Crossref | become a Crossref identifier, for example `grid.4242.7` becomes `10.13039/42427` | keep their value and type |
| ISO keywords | leaves out the MSL keywords and the GCMD platforms, because the names of the lists have changed since the stylesheet was written | writes them |
| Coverage with only one time | loses its period in the file | writes `2025-04-01T10:00:00+02:00/2025-04-02`. Such an entry can be saved, but not submitted. |
| Coverage with only an end date | loses its period in the file, although it can be submitted | writes `/2024-01-31` |
| Coverages with the same period | the period is written once, so the second place loses it when the file is loaded | writes it once for each place |
| Coverage, loading | combines places and periods in the order of the file. They get mixed up if an earlier place has no date, or if only some periods have times, because ELMO writes those without times last. | writes entries with a date first and all periods in the order of the places, and uses the ISO part to combine them. If a file has no ISO part, RELMO cannot know either. |
| Coverage, description | treats the text like a coordinate and removes zeros and a full stop at its end, "Site no. 10" becomes "Site no. 1" | leaves the text as it is |
| Contact persons with an ORCID, loading | appear twice among the contributors, once without the ORCID | appear once |
| Authors with only a `creatorName`, loading | lose their name, and disappear if they have no ORCID | the name is split at the comma |
| Affiliation identifiers that are not from ROR, loading | become a ROR address, for example `https://ror.org/grid.23731.34`. An ISNI is too long for the database, so the dataset cannot be saved. | are left out, the name stays |
| Related work without a type | writes an empty `relatedIdentifierType` | leaves the attribute out. Neither can be submitted. |
| ISO `schemaLocation` | points to `file:///C:/xampp/…` | points to the official address |

### Mistakes in the files for ICGEM that RELMO does not repeat

The [schema of ICGEM](https://github.com/Daetha/ICGEMxsd) refuses the first four. RELMO reads both spellings.

| Area | ELMO | RELMO |
| --- | --- | --- |
| Reciprocal flattening | `reciprocalFlattening` | `inverseFlattening` |
| Detail of a data source | `Density Model` | `Density model` |
| Data source "Satellite" without a satellite | writes no `satelliteValueName` | writes an empty one |
| Dataset without a DOI | the placeholder `10.5072/placeholder` is meant to stand in for it, but does not reach the file | leaves out the DOI. ICGEM gets such a file only to prepare the upload, it waits for the DOI. |
| Numbers such as the gravity constant | are calculated with, so `0.3986004415D+15` becomes `0.3986004415` | keep all digits. Only the exponent `D` becomes `E`, because XML does not know it. |
| Satellites that are GCMD platforms, too | appear twice among the keywords | appear once |
| JSON-LD | lacks the file format and the models that a model is derived from | contains them, like the XML file |

### Other differences

| Area | ELMO | RELMO | Reason |
| --- | --- | --- | --- |
| A contact person who is an author and a contributor | appears twice as a contact | appears once, if name, affiliation and email address fit together | It is the same person. |
| Line breaks | `\r\n` as sent by the browser | `\n` | An XML parser changes them to `\n` anyway. |
| Empty ISO elements | are written | are left out | They say nothing. |

### The same as ELMO, although one might expect otherwise

- ISO contains neither chronostratigraphic keywords nor GEMET keywords.
- JSON-LD contains no email addresses, because it is made from DataCite, which has no field for them.
- Drafts can be saved without required fields. Their DataCite part is then incomplete and does not match the schema.

## Submitting

`crates/relmo-core/src/validation.rs` holds the rules. They are those of ELMO, except for longer endings of email addresses (see above). The server applies them again and additionally checks the DOI, the version and the license, as ELMO does.

| Area | ELMO | RELMO | Reason |
| --- | --- | --- | --- |
| Submitted datasets | stay in the database | are deleted after 30 days | RELMO has no database. The curators work with the files in the mail. |
| Data description in the mail | has the ending of the uploaded file | has the ending that fits its content | The curators should not get a PDF that is named `.exe`. |
| Confirmation | one for each combination of name and address | one for each address | |
| Link to the data in the mail | is written into the HTML as it is | is escaped | Otherwise anybody could put their own HTML into the mail to the curators. |
| Data description of a gravity field model that has a DOI already | reaches nobody, because only ICGEM gets a mail and the file is not in it | is in the mail to ICGEM | |
| Gravity field models, the two GCMD keywords that every model gets for the curators | only in the DataCite part | in the ISO part, too | |
| Feedback | contains the IP address of the visitor | contains the title of the instance | data protection |
| Feedback that cannot be sent | is added to `feedback_backup.txt` next to `index.php` | is kept in the storage folder | That folder is not reachable from the web. |
| Session | cookie of PHP | cookie `relmo_session`, only for the path of the instance | ELMO and RELMO run on the same host during the beta test. |

## API

`crates/relmo-server/tests/contract.rs` sends 309 requests to all 47 addresses of `/api/v2` and compares status, headers and body with what ELMO answered. These are the differences.

| Area | ELMO | RELMO | Reason |
| --- | --- | --- | --- |
| `/dataset/export/…`, `/dataset/icgem_export/…` | open to everybody | needs the API key and only knows submissions of the last 30 days | The files contain email addresses, and the numbers can be guessed. |
| `/update/ror` | reads the CSV file of ROR at Zenodo. Its columns have different names since December 2025, so all organisations lose their names with the next update. | takes the list from ERNIE, or the JSON file of ROR if ERNIE does not have it | ERNIE has the list already. The JSON file is the main file of ROR and has a documented format. |
| `/vocabs/thesauri/availability` | repeats what ERNIE says | a thesaurus that ERNIE offers but does not deliver is not available | The form would show a thesaurus that cannot be opened. |
| `id` of entries that ERNIE has but ELMO's installation does not | the next free number in the database, or `null` until the entry has been stored | 1000 + the number at ERNIE | Without a database, the number has to be the same after every restart. |
| `rights_id` of licenses | number in the database | number at ERNIE | same reason |
| `error` of the licenses | only in the answer to the request that failed | the last error until ERNIE answers again | Whoever looks at the state wants to know the reason. After a failure, RELMO waits 60 seconds before it asks ERNIE again. |
| Error texts of failed downloads | those of cURL | those of the Rust library | |
| Time zones west of Greenwich with half hours | one hour too far, for example `UTC-04:30 (America/St_Johns)` | `UTC-03:30 (America/St_Johns)` | ELMO rounds the hours in the wrong direction. |
| Warnings of PHP | can appear in front of the JSON, which is then unreadable | do not exist | |
| `Content-Type` of JSON | is `text/html` in some answers | is always `application/json` | |
| Thesauri | are sent completely every time | have an `ETag`, so the browser can keep them | They have up to several megabytes. |
