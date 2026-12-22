// Stands in for ERNIE with the answers that the tests of the server use.
//
// Usage: node ernie.mjs 127.0.0.1:8185

import { readFileSync } from "node:fs";
import { createServer } from "node:http";

const file = new URL("../../crates/relmo-server/tests/contract/upstream.json", import.meta.url);
const answers = JSON.parse(readFileSync(file, "utf8")).up;
const [host, port] = process.argv[2].split(":");

createServer((request, response) => {
  const { status = 200, body, text } = answers[request.url] ?? { status: 404, body: { error: "unknown" } };
  response.writeHead(status, { "content-type": "application/json" });
  response.end(text ?? JSON.stringify(body));
}).listen(Number(port), host);
