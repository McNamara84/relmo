# Betrieb unter einem Unterpfad

Alle Varianten laufen aus demselben Docker-Image unter verschiedenen Pfaden, etwa `/relmo` und `/relmo-msl`. Dioxus legt den Basispfad eines Release-Builds beim Kompilieren fest (geprüft mit Version 0.7.10). Damit wäre je Pfad ein eigenes Image nötig. RELMO umgeht das so:

1. Die Oberfläche wird direkt mit `cargo` und `wasm-bindgen` gebaut, nicht mit `dx`. So entstehen nur relative Adressen (`scripts/build-web.mjs`).
2. `relmo-server` setzt bei jedem Aufruf der Startseite das Element `<base href="…">` ein.
3. Die Funktionen `asset` und `router` von Dioxus bleiben ausgeschaltet, denn beide erzeugen absolute Adressen. Braucht RELMO später mehrere Seiten mit eigener Adresse, muss die Navigation den Basispfad zur Laufzeit aus der Seite lesen.

Beide üblichen Anordnungen funktionieren:

- **Der Proxy entfernt den Pfad** (Traefik mit `stripprefix`, wie bei ELMO) und nennt ihn in `X-Forwarded-Prefix`. Der Server braucht keine Angabe.
- **Der Proxy reicht den Pfad durch**, oder es gibt keinen. Dann nennt `RELMO_BASE_PATH` den Pfad. Diese Angabe hat Vorrang vor dem Header.

`X-Forwarded-Prefix` wird nur als einfacher Pfad angenommen. Fremde Adressen und Sonderzeichen führen zum Basispfad `/`.
