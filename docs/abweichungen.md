# Abweichungen von ELMO

RELMO soll dasselbe können wie ELMO. Wo es sich bewusst anders verhält, steht es hier. Vergleichsstand ist der Branch `dev` von ELMO (64dc6cb).

## Bewusst anders

| Bereich | ELMO | RELMO | Grund |
| --- | --- | --- | --- |
| Karte, „Abbrechen“ | leert die Koordinaten der Zeile | lässt sie unverändert | „Abbrechen“ soll nichts löschen. Zum Leeren gibt es einen eigenen Knopf. |
| Karte, Zeichnen | schreibt sofort ins Formular | schreibt erst mit „Übernehmen“ | gleicher Grund |
| Karte, Werkzeuge | Punkt (Vorgabe) und Rechteck | zusätzlich „Bewegen“ als Vorgabe | Auf dem Handy setzt sonst jedes Antippen einen Punkt. |
| Karte, Bedienung ohne Maus | nur Zoom per Tastatur | „Punkt in Kartenmitte“ und „Ausschnitt übernehmen“ | WCAG 2.2, Kriterium 2.1.1 |
| Koordinaten aus der Karte | bis zu 15 Nachkommastellen | 6 Nachkommastellen (etwa 10 cm) | Mehr Stellen täuschen eine Genauigkeit vor, die ein Klick nicht hat. |
| E-Mail-Adresse | Endung mit 2 bis 4 Buchstaben | auch längere Endungen | Adressen wie `name@institut.science` sind gültig. |
| Reihenfolge der Autoren | Ziehen und Knöpfe | zusätzlich Pfeiltasten auf dem Griff, Ansage der neuen Position | schneller ohne Maus, Rückmeldung für Screenreader |
| Thesaurus, Suche | sucht die Eingabe am Stück | ab 2 Zeichen, die Wörter dürfen in anderer Reihenfolge stehen | „rock igneous“ findet „igneous rock“. |
| Browser-Speicher | Schlüssel wie `userLanguage` | Schlüssel beginnen mit `relmo.` | ELMO und RELMO laufen während des Beta-Tests auf derselben Adresse. |

## Im Prototyp noch nicht enthalten

- Suche nach ORCID und ROR; Affiliations sind vorerst freier Text.
- Vorschläge beim Tippen im Schlagwortfeld und die Thesauri von GCMD, ICS und GEMET. Als Beispiel dient das MSL-Vokabular mit knapp 3.000 Begriffen.
- Datum, Uhrzeit und Zeitzone der Abdeckung.
- Hilfe-Symbole, Anleitung, alle übrigen Formulargruppen, Speichern, Laden und Absenden.
