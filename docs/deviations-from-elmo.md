# Deviations from ELMO

RELMO should be able to do the same as ELMO. This page lists where it behaves differently on purpose. It is compared with ELMO's branch `dev` (64dc6cb).

## User interface

### Entering data

| Area | ELMO | RELMO | Reason |
| --- | --- | --- | --- |
| Layout | one or two fields in a row, whatever goes into them | The width of a field follows its content, so short fields share a row. The order is the same. | The form is about half as long. |
| Finding a section | by scrolling | An overview lists the sections in the order of the form, says which ones are incomplete, complete or wrong, and leads to them. From a window width of 1440 px, it stands next to the form, below that it is a menu under the header. | The form has 12 to 14 sections. |
| Bar at the bottom | "Clear", "Load", "Save as XML", "Save as JSON-LD", "Submit", "Feedback" | "Submit" comes first and "Clear" is at the other end. Phones show "Submit", "Save" for XML and "More" for the rest. | "Clear" deletes everything, so nobody should hit it by accident. On phones, one row leaves more room for the form. |
| Coverages, funding and data sources | start with an empty entry | start empty, like authors and contributors, also after clearing the form or loading a file without them. An empty list is a single line with the buttons to add something. | An empty entry took a lot of space and looked like something that has to be filled in. The files are the same, because empty entries are not written. |
| Keywords from a vocabulary | each one shows its whole path | those with the same path stand together below it | The path is there only once. Screen readers and the tooltip still name it for each keyword. |
| Labels of the publication year, the language and the embargo | contain the format or a condition | are shorter, the rest is in the hint and the help | They fit above narrow fields. |
| Title | a single line that cuts off long titles | grows with the title | |
| Map, "Cancel" | clears the coordinates of the row | leaves them unchanged | "Cancel" should not delete anything. There is a separate button for clearing. |
| Map, drawing | writes to the form immediately | only writes on "Accept" | same reason |
| Map, tools | point (default) and rectangle | additionally "Move" as the default | On a phone, every tap would set a point otherwise. |
| Map, use without a mouse | only zoom with the keyboard | "Point at map centre" and "Use visible area" | WCAG 2.2, criterion 2.1.1 |
| Coordinates from the map | up to 15 decimal places | 6 decimal places (about 10 cm) | More digits suggest a precision that a click does not have. |
| Time zone | a list of zones with a fixed offset from UTC | the zones that the browser knows, with the offset on the entered date | In summer, `Europe/Berlin` is UTC+02:00 (ELMO issue 1362). |
| Email address | ending of 2 to 4 letters | longer endings as well | Addresses such as `name@institute.science` are valid. |
| Order of authors, contributors and related works | dragging, for some also buttons | dragging, buttons and arrow keys on the handle, the new position is announced | WCAG 2.2, criterion 2.5.7 |
| Map, 180° meridian | a rectangle across it becomes the rest of the earth | the western edge may be larger than the eastern one, as in DataCite, and the map shows this side of the earth | Otherwise a dataset about Fiji is in the Atlantic. |
| Latitude, smallest and largest | may be the wrong way round | are checked | Such a place does not exist. |
| Coordinates with a decimal comma | are refused | the comma becomes a point | |
| Affiliations from ORCID | replace the entered ones, even if ORCID has none. Those without a ROR ID are left out. | only replace them if ORCID has some, those without a ROR ID come with their name | Nothing should get lost. |
| Institutions as authors or contributors | have a name. A ROR ID of their own is lost when a file is loaded. | also have a field for their ROR ID. While the name is typed, ROR suggests institutions with their ID. | The ID says which institution is meant. ERNIE reads and writes it as well. |
| Affiliations, shortest search | 3 characters | 2 characters | There are organisations such as TU and EU. |
| Affiliations and organisations, search | the beginning of a name comes first, and the search stops after a few hits. `KIT`, `AWI` or `NASA` do not find the organisations with this abbreviation. | exact names and abbreviations come first, and the search looks at the whole list. Among organisations with the same abbreviation, those with many relations to others in ROR come first (`tools/ror/prominent.py` makes the list of them), then those with the most names, and companies come last. | Most people type the abbreviation, and most of them mean the well-known organisation. |
| Searches with too little text | show nothing | say how many characters they need | Otherwise it looks like there are no matches. |
| First name of a contributor | required | optional, as for authors | Some people have only one name. |
| Website of a contact person, URI of an award | `example.org` is accepted and written like that, addresses with umlauts are refused | `https://` is added, umlauts are possible, and the URI of an award can be a DOI | Without a scheme, it is no address that a program can open. |
| ISSN | any eight digits | the check digit is checked, as for an ISBN | |
| Thesaurus, search | searches for the input as a whole | from 2 characters, the words may be in a different order | "rock igneous" finds "igneous rock". |
| Thesaurus, name of a vocabulary such as "Science Keywords" | can be chosen | cannot be chosen, unless a file contains it already | It says nothing about the data. |
| Free keywords from a CSV file | are split at every comma, umlauts of files that are not in UTF-8 get lost | quotes work as in every CSV file, and UTF-8, UTF-16 and Windows-1252 are recognised | |
| Lists with more matches than they show | end without a message | say how many matches there are | |
| Removing an entry | is final | can be undone for 30 seconds | |
| Related work, type | is checked against ERNIE's patterns | same, but types from a file that ERNIE does not offer are kept and not checked | Loading and saving a file should not change it. |
| Related work, recognising the type | no type if several of ERNIE's patterns fit | same, but an identifier that names its type, such as `PMID:…`, `swh:…` or `urn:…`, gets this type | ERNIE's pattern for RRID accepts any two words with a colon between them. |
| MSL, laboratories | one row with a list for each laboratory | one list that can be searched by name, affiliation, country and domain, for any number of laboratories | |
| MSL, vocabularies | two trees below each other | one tree with two headings | The arrow keys reach all of them. |
| MSL, version of the vocabularies | 1.3, and an update asks for this version first | 1.4, and an update asks for the latest version first | Version 1.4 has 132 new concepts and lacks 112 of the old ones. |
| Text in the search field of laboratories, thesauri, instruments or satellites that has not led to an entry | is not taken over, without a message | is marked, and the dataset cannot be saved or submitted before the field is empty | It looks like a part of the dataset. |
| Messages below fields | appear at different moments | appear when somebody has left the field or tried to submit | It is irritating to read about a mistake while still typing. |

### Editions

| Area | ELMO | RELMO | Reason |
| --- | --- | --- | --- |
| Edition for IGSN | exists | does not exist | ELMO does not develop it any further. An IGSN as the identifier of a related work is still possible. |
| GEM, coverage | The release 2.2.2 leaves out the spatial and temporal coverage. On `dev`, the switch for that is no longer in the compose file, but the tests still expect a form without it. | leaves this section out | Models are global, and temporal models have a period of their own. |
| A file from another edition | everything that this edition has no field for is lost without a message | the form also shows the sections that the file needs, until it is cleared | Nothing should get lost, and nobody should submit what they cannot see. |
| Laboratories in a file that are not in ERNIE's list | leave an empty row | stay as they are in the file, and a message says that they are not in the list | same reason |
| Laboratories in a file whose number belongs to another name in ERNIE's list | get the name from the list without a message | stay as they are in the file. A message says which name the list has, and a button takes it over. | Some laboratories have been renamed, but some published datasets contain the number of a wrong laboratory. Only a person can tell. |
| Free keywords that every new MSL dataset has | are missing after taking over the metadata of a DOI that lacks them | are added | The result is a new dataset, too, and the catalogue looks for them. |

### Gravity field models

| Area | ELMO | RELMO | Reason |
| --- | --- | --- | --- |
| Language of the page | always English | English, German or French, the metadata are still in English | |
| Resource type | has to be chosen from a list with one entry | is chosen from the start | |
| Radius | the label says "in km" | "in metres" | ICGEM's schema and all model files use metres. |
| Other temporal resolutions | a check box shows a second field | "Other" is an entry of the list | |
| Header of a model file | empties the fields that it does not mention | leaves them unchanged | Nothing should get lost. |
| Header of a model file, fields | fills in the fields of the characteristics | also fills in the name of the model and the file format | Both are in the header, too. Some files give their own name, such as `Tongji-GMMG2025S.gfc`, so the ending is left out. A header without a format belongs to an icgem1.0 file, because only icgem2.0 has to be named. |
| Header of a model file, radius of a model with ellipsoidal harmonics | is not used, without a message | is not used, and a message says so | These models have a reference ellipsoid instead. |
| Numbers of the characteristics | can be zero, and any number can be a flattening, for example 298 | have to be possible: positive radius, axes, gravity constant and depth, a semiminor axis that is not longer than the semimajor one, a flattening from 0 to less than 1, a reciprocal flattening greater than 1 | Nobody could calculate with the model. |
| Value of the reference ellipsoid | can be entered before somebody has chosen what it is, and is then missing in the file | can be entered after that, and disappears if the choice is taken back | Nothing should get lost. |
| Data source "Elevation/Terrain" after the type of the model has changed | becomes a satellite without a message | stays and is marked. The dataset cannot be submitted like that. | Only topographic models are calculated from the terrain, but whoever has entered the source should decide. |
| Name of the model in the title | is only added in the file | same, and a hint below the title shows the result | Otherwise nobody knows where it comes from. |
| Details of a data source | the first entry applies until somebody chooses another one | have to be chosen | Otherwise a wrong detail can go unnoticed. |
| Data source that nobody has filled in | becomes a satellite without a name in the file | is left out | |

### Saving, loading and submitting

| Area | ELMO | RELMO | Reason |
| --- | --- | --- | --- |
| Something is missing | a dialog says so, the fields are red | the dialog also lists the fields, and choosing one leads there. A DOI or version that cannot be submitted is in the same list, and the field is red, too. | WCAG 2.2, criteria 3.3.1 and 3.3.3 |
| Autosave | after 15 seconds without a change | after 3 seconds without a change, at the latest after 10 seconds, and when the page is left. The browser warns if there are changes that are not saved. | Whoever types without a pause should not lose everything. |
| Loading a file or the metadata of a DOI | says nothing about details that the form has no field for, or that it changes | lists them | They would be missing or different in the next file without anybody noticing. |
| Loading a gravity field model | The satellites come back as keywords, the models that it is derived from as related works, and the title with the name of the model. After a change of the model, the old ones stay in the file, too. | leaves out what follows from the model, it is written again when saving | Otherwise a file could contain two names, or satellites that the model no longer uses. |
| Taking over the metadata of a DOI for a gravity field model | takes over the resource type, which the list may not have, such as "Model" | sets "Dataset" and says so. The file format of the model is taken over, too. | Gravity field models are always datasets here. |
| A file for ICGEM in another edition | a dialog links to a page at ICGEM that no longer exists | same dialog, with a link to RELMO's own edition for gravity field models (setting `RELMO_GEM_URL`) | |
| JSON-LD of a gravity field model | is saved without a message | the dialog says that the model itself is only in the XML file | |
| Loading a year or a month instead of a day | leaves the date field empty without a message | A period starts on the first day and ends on the last one, `2019/2021` becomes `2019-01-01/2021-12-31`. "Date created" and "Embargo until" stay empty. The list mentions both. | A date field can only show whole days. |
| GEMET keywords | have the address `…/gemet/group/9184`, because ERNIE only corrects the addresses of the groups themselves | have the address of the concept, `…/gemet/concept/9184`, also in files that are loaded | The other address belongs to nothing or to something else. |
| MSL keywords from a DOI that ERNIE has registered | become free keywords, because ERNIE gives the address `https://epos-msl.uu.nl/voc` without a slash at the end | are recognised by the name of the vocabulary | Otherwise they would lose their address. |
| Files | are written by the server | are written in the browser | It also works while the server is away. |
| Clearing the form | leaves the draft on the server until the next change | deletes the draft | Otherwise the cleared data would come back on the next visit. |
| Restoring a draft | Escape closes the question without a decision | needs a decision | The next change would overwrite the draft. |
| File for the data upload | setting `DATA_UPLOAD_URL`, which is switched off | does not exist | |

### Everything else

| Area | ELMO | RELMO | Reason |
| --- | --- | --- | --- |
| Guide | a page of its own with a design of its own | has the design and the menus of the form | |
| Help, guide and privacy policy | only in English | in English, German and French. For the privacy policy, the English version is authoritative. | |
| Privacy policy | mentions videos from YouTube | does not, because there are none. It also describes the drafts, the submitted files and the requests to ORCID. | It has to describe what RELMO does. |
| Help for the resource type | without definitions if ERNIE has none | with the definitions of DataCite | |
| Content Security Policy | does not exist | allows only scripts and connections that the form needs | It limits the damage if somebody gets foreign code into a page. |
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
| ISO keywords | leaves out the MSL keywords and the GCMD platforms, because the names of the lists have changed since the stylesheet was written | writes them. The MSL keywords belong to the thesaurus "EPOS MSL vocabulary", with its version and address. Other versions than the current one have no date. |
| Coverage with only one time | loses its period in the file | writes `2025-04-01T10:00:00+02:00/2025-04-02`. Such an entry can be saved, but not submitted. |
| Coverage with only an end date | loses its period in the file, although it can be submitted | writes `/2024-01-31` |
| Coverages with the same period | the period is written once, so the second place loses it when the file is loaded | writes it once for each place |
| Coverage, loading | combines places and periods in the order of the file. They get mixed up if an earlier place has no date, or if only some periods have times, because ELMO writes those without times last. | writes entries with a date first and all periods in the order of the places, and uses the ISO part to combine them. If a file has no ISO part, RELMO cannot know either. |
| Coverage, description | treats the text like a coordinate and removes zeros and a full stop at its end, "Site no. 10" becomes "Site no. 1" | leaves the text as it is |
| Contact persons who are authors, saving | have no `nameType` | are of the type "Personal", as in the published datasets of GFZ |
| Contact persons with an ORCID, loading | appear twice among the contributors, once without the ORCID | appear once |
| Authors with only a `creatorName`, loading | lose their name, and disappear if they have no ORCID | the name is split at the comma |
| Affiliation identifiers that are not from ROR, loading | become a ROR address, for example `https://ror.org/grid.23731.34`. An ISNI is too long for the database, so the dataset cannot be saved. | are left out, the name stays |
| Related work without a type | writes an empty `relatedIdentifierType` | leaves the attribute out. Neither can be submitted. |
| Contributors without a role | get the role "Other" in the file, so the form no longer asks for it after loading | stay without a role. They cannot be submitted. |
| ISO, dataset without a DOI | contains the identifier `doi:N/A` and a link to `http://doi.org/N/A` | leaves both out |
| ISO, date of a thesaurus | the day on which ELMO has fetched it | the day of ERNIE's version, for example 2026-05-13 for the chronostratigraphic chart |
| ISO `schemaLocation` | points to `file:///C:/xampp/…` | points to the official address |
| ISO, structure | does not match the schema of ISO 19139: several `MD_Keywords` in one `descriptiveKeywords`, a citation without a date if "date created" is empty, periods without an end | matches it. What is missing has a `nilReason` or an `indeterminatePosition`. |
| ISO keywords from the chronostratigraphic chart and GEMET | are left out | are written |
| Entries that are not complete, such as a related work without a relation | are partly left out by "Save as XML" | are written, so the same form comes back when the file is loaded. They cannot be submitted. |
| Time zone with a name, loading | `America/New_York` becomes any other zone with the same offset | stays |
| Licenses, loading | are only recognised if their address is spelled exactly as in ERNIE's list | are recognised by their identifier, address or name, for example `CC BY 4.0`, `http://creativecommons.org/licenses/by/4.0` or the old identifier `GPL-3.0+` for `GPL-3.0-or-later`. The addresses of common licenses are recognised even if there is no list from ERNIE. The address of the GPL alone does not say which version it means, so it stays as it is. |
| Descriptions that contain HTML, loading | show tags such as `<br>` | become plain text with line breaks |
| Several main titles, ISO | only the first one is written | the others become an `alternateTitle` |
| Laboratories | have the affiliation in their name, too, for example `Rock Physics Laboratory - Utrecht University` | have only their name and `nameType="Organizational"`, as in published datasets. Files with the long name are recognised. |
| MSL keywords from a published dataset | consist of the last concept, for example `cohesion`, which exists twice | get their whole path from the vocabulary. If a concept is only known in another vocabulary, it stays as it is. |

### Mistakes in the files for ICGEM that RELMO does not repeat

The [schema of ICGEM](https://github.com/Daetha/ICGEMxsd) refuses the first four. RELMO reads both spellings.

| Area | ELMO | RELMO |
| --- | --- | --- |
| Reciprocal flattening | `reciprocalFlattening` | `inverseFlattening` |
| Detail of a data source | `Density Model` | `Density model` |
| Data source "Satellite" without a satellite | writes no `satelliteValueName`, and the dataset can be submitted | writes an empty one, and the dataset cannot be submitted |
| Dataset without a DOI | the placeholder `10.5072/placeholder` is meant to stand in for it, but does not reach the file | writes the placeholder, because the schema wants an identifier. It is not shown when the file is loaded. |
| Numbers such as the gravity constant | are calculated with, so `0.3986004415D+15` becomes `0.3986004415` | keep all digits. Only the exponent `D` becomes `E`, because XML does not know it. |
| Details of the density without a type of density information | are missing without a message | are in the file |
| Satellites that are GCMD platforms, too | appear twice among the keywords | appear once |
| JSON-LD | lacks the file format and the models that a model is derived from | contains them, like the XML file |

### Other differences

| Area | ELMO | RELMO | Reason |
| --- | --- | --- | --- |
| A contact person who is an author and a contributor | appears twice as a contact | appears once, if name, affiliation and email address fit together | It is the same person. |
| Line breaks | `\r\n` as sent by the browser | `\n` | An XML parser changes them to `\n` anyway. |
| Empty ISO elements | are written | are left out | They say nothing. |

### The same as ELMO, although one might expect otherwise

- JSON-LD contains no email addresses, because it is made from DataCite, which has no field for them.
- "Save as XML" works without required fields. The DataCite part is then incomplete and does not match the schema.

## Submitting

`crates/relmo-core/src/validation.rs` holds the rules. They are those of ELMO, except for longer endings of email addresses (see above). The server applies them again and additionally checks the DOI, the version and the license, as ELMO does.

| Area | ELMO | RELMO | Reason |
| --- | --- | --- | --- |
| Submitted datasets | stay in the database | are deleted after 30 days | RELMO has no database. The curators work with the files in the mail. |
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
| `/affiliations/search` | see "Affiliations and organisations, search" above | same | same reason |
| `/doi/lookup/…` | 17 attributes of DataCite's record | additionally `publisher`, `alternateIdentifiers` and `relatedItems` | The form says that it has no fields for them. |
| `/vocabs/thesauri/availability` | repeats what ERNIE says | a thesaurus that ERNIE offers but does not deliver is not available | The form would show a thesaurus that cannot be opened. |
| `id` of entries that ERNIE has but ELMO's installation does not | the next free number in the database, or `null` until the entry has been stored | 1000 + the number at ERNIE | Without a database, the number has to be the same after every restart. |
| `rights_id` of licenses | number in the database | number at ERNIE | same reason |
| `error` of the licenses | only in the answer to the request that failed | the last error until ERNIE answers again | Whoever looks at the state wants to know the reason. After a failure, RELMO waits 60 seconds before it asks ERNIE again. |
| Error texts of failed downloads | those of cURL | those of the Rust library | |
| Time zones west of Greenwich with half hours | one hour too far, for example `UTC-04:30 (America/St_Johns)` | `UTC-03:30 (America/St_Johns)` | ELMO rounds the hours in the wrong direction. |
| Warnings of PHP | can appear in front of the JSON, which is then unreadable | do not exist | |
| `Content-Type` of JSON | is `text/html` in some answers | is always `application/json` | |
| Thesauri | are sent completely every time | have an `ETag`, so the browser can keep them | They have up to several megabytes. |
