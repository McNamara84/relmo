// Stands in for ERNIE with the answers that the tests of the server use.
//
// Usage: node ernie.mjs 127.0.0.1:8185

import { readFileSync } from "node:fs";
import { createServer } from "node:http";

const file = new URL("../../crates/relmo-server/tests/contract/upstream.json", import.meta.url);
const answers = JSON.parse(readFileSync(file, "utf8")).up;

/** ERNIE names more about each laboratory than the tests of the server need. */
const laboratory = (identifier, name, affiliation_name, affiliation_ror, scientific_domain, country) => ({
  identifier,
  name,
  display_name: `${name} - ${affiliation_name}`,
  affiliation_name,
  affiliation_ror,
  scientific_domain,
  country,
});
answers["/ernie/api/v1/vocabularies/msl-laboratories"].body.data = [
  laboratory("b2f0", "Rock Physics Laboratory", "Utrecht University", "https://ror.org/04pp8hn57", "Rock and melt physics", "Netherlands"),
  // Only the number and one of the names are always there.
  { identifier: "77aa", name: "Laboratory without details" },
  laboratory("9d1c", "HelTec - Helmholtz Laboratory for Tectonic Modelling", "GFZ", "https://ror.org/04z8jg394", "Analogue modelling", "Germany"),
  laboratory("0c5e", "Fort Hoofddijk Laboratory", "Utrecht University", "https://ror.org/04pp8hn57", "Paleomagnetism", "Netherlands"),
  laboratory("5e21", "Analogue Laboratory", "University of Bern", "https://ror.org/02k7v4d05", "Analogue modelling", "Switzerland"),
];

const [host, port] = process.argv[2].split(":");

createServer((request, response) => {
  const { status = 200, body, text } = answers[request.url] ?? { status: 404, body: { error: "unknown" } };
  response.writeHead(status, { "content-type": "application/json" });
  response.end(text ?? JSON.stringify(body));
}).listen(Number(port), host);
