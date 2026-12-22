# Deviations from ELMO

RELMO should be able to do the same as ELMO. This page lists where it behaves differently on purpose. It is compared with ELMO's branch `dev` (64dc6cb).

## Different on purpose

| Area | ELMO | RELMO | Reason |
| --- | --- | --- | --- |
| Map, "Cancel" | clears the coordinates of the row | leaves them unchanged | "Cancel" should not delete anything. There is a separate button for clearing. |
| Map, drawing | writes to the form immediately | only writes on "Accept" | same reason |
| Map, tools | point (default) and rectangle | additionally "Move" as the default | On a phone, every tap would set a point otherwise. |
| Map, use without a mouse | only zoom with the keyboard | "Point at map centre" and "Use visible area" | WCAG 2.2, criterion 2.1.1 |
| Coordinates from the map | up to 15 decimal places | 6 decimal places (about 10 cm) | More digits suggest a precision that a click does not have. |
| Email address | ending of 2 to 4 letters | longer endings as well | Addresses such as `name@institute.science` are valid. |
| Order of the authors | dragging and buttons | additionally arrow keys on the handle, the new position is announced | faster without a mouse, feedback for screen readers |
| Thesaurus, search | searches for the input as a whole | from 2 characters, the words may be in a different order | "rock igneous" finds "igneous rock". |
| Browser storage | keys such as `userLanguage` | keys start with `relmo.` | ELMO and RELMO run on the same host during the beta test. |

## Not yet part of the prototype

- Search for ORCID and ROR; affiliations are free text for now.
- Suggestions while typing in the keyword field, and the thesauri from GCMD, ICS and GEMET. The MSL vocabulary with almost 3,000 concepts serves as an example.
- Date, time and time zone of the coverage.
- Help icons, guide, all other form groups, saving, loading and submitting.
