// Records what ELMO answers to the requests in crates/relmo-server/tests/contract.
//
// Usage: node record.mjs <elmo directory> [scenario ...]
//
// The script runs ELMO in PHP's built-in server and plays the part of ERNIE, DataCite
// and the other services that ELMO asks. README.md tells how to prepare ELMO.

import { execFileSync, spawn } from "node:child_process";
import { cpSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import path from "node:path";
import { setTimeout as sleep } from "node:timers/promises";

const [elmo, ...wanted] = process.argv.slice(2);
if (!elmo) {
  console.error("Usage: node record.mjs <elmo directory> [scenario ...]");
  process.exit(2);
}
if (process.env.DB_NAME !== "elmo_reference") {
  console.error("This script empties the database, so its name has to be elmo_reference.");
  process.exit(2);
}

const contract = path.join(import.meta.dirname, "../../crates/relmo-server/tests/contract");
const read = (name) => JSON.parse(readFileSync(path.join(contract, name), "utf8"));
const scenarios = read("scenarios.json");
const answersOf = read("upstream.json");

// Hosts in ELMO's code and the part of the stand-in that answers for them.
const HOSTS = {
  "https://api.datacite.org": "datacite",
  "https://api.crossref.org": "crossref",
  "https://zenodo.org": "zenodo",
  "http://api.timezonedb.com": "timezonedb",
  "https://raw.githubusercontent.com/UtrechtUniversity/msl_vocabularies/main/vocabularies/combined/editor": "msl",
};

let state = "up";
let upstream;
const standIn = createServer((request, response) => {
  if (state === "down") {
    request.socket.destroy();
    return;
  }
  const missingKey =
    request.url.startsWith("/ernie/") && request.headers["x-api-key"] !== "ernie-key";
  const answer = missingKey
    ? { status: 401, body: { error: "Unauthorized" } }
    : (answersOf[state][request.url] ?? answersOf.up[request.url] ?? { status: 404, body: { message: "Not Found" } });
  response.statusCode = answer.status ?? 200;
  if (answer.base64) {
    response.end(Buffer.from(answer.base64, "base64"));
  } else if (answer.text) {
    response.end(answer.text);
  } else {
    response.setHeader("Content-Type", "application/json");
    response.end(JSON.stringify(answer.body).replaceAll("{upstream}", upstream));
  }
});
await new Promise((resolve) => standIn.listen(0, "127.0.0.1", resolve));
upstream = `http://127.0.0.1:${standIn.address().port}`;

/** A copy of ELMO without files of earlier runs that asks the stand-in instead of the world. */
function copyOfElmo() {
  const root = mkdtempSync(path.join(tmpdir(), "elmo-contract-"));
  for (const name of readdirSync(elmo)) {
    if (!["node_modules", ".git", "storage", "tests"].includes(name)) {
      cpSync(path.join(elmo, name), path.join(root, name), { recursive: true });
    }
  }
  execFileSync("mkdir", ["-p", path.join(root, "storage/cache"), path.join(root, "storage/drafts")]);
  const files = [
    "feature_flags.php",
    ...["Doi", "Vocab"].map((name) => `api/v2/controllers/${name}Controller.php`),
    "api/v2/services/IdentifierDetectionService.php",
  ];
  for (const file of files) {
    let code = readFileSync(path.join(root, file), "utf8");
    for (const [host, part] of Object.entries(HOSTS)) {
      code = code.replaceAll(host, `${upstream}/${part}`);
    }
    code = code.replaceAll("CURLOPT_PROTOCOLS_STR => 'https'", "CURLOPT_PROTOCOLS_STR => 'http'");
    writeFileSync(path.join(root, file), code);
  }
  cpSync(path.join(contract, "affiliations.json"), path.join(root, "json/affiliations.json"));
  // The rules of ELMO's .htaccess that matter for the API.
  writeFileSync(
    path.join(root, "contract-router.php"),
    "<?php chdir(__DIR__ . '/api'); $_SERVER['SCRIPT_NAME'] = '/api/index.php'; require __DIR__ . '/api/index.php';",
  );
  return root;
}

/** Makes everything that ELMO got from ERNIE look older. */
function age(root, seconds) {
  const cache = path.join(root, "storage/cache");
  for (const name of readdirSync(cache).filter((name) => name.endsWith(".json"))) {
    const file = path.join(cache, name);
    const content = JSON.parse(readFileSync(file, "utf8"));
    content.lastUpdated = new Date(Date.parse(content.lastUpdated) - seconds * 1000)
      .toISOString()
      .replace(/\.\d+Z$/, "+00:00");
    if (content.fetchedAt) {
      content.fetchedAt -= seconds;
    }
    writeFileSync(file, JSON.stringify(content));
  }
}

const KEYS = { right: "relmo-contract-key", wrong: "something-else" };
const HEADERS = ["content-type", "cache-control", "content-disposition"];

async function run(scenario, port) {
  const root = copyOfElmo();
  const environment = {
    ...process.env,
    TZ: "UTC",
    NO_PROXY: "127.0.0.1",
    ERNIE_URL: scenario.ernie === false ? "" : `${upstream}/ernie`,
    ERNIE_API_KEY: scenario.ernie === false ? "" : "ernie-key",
    ELMO_API_KEY: KEYS.right,
    TIMEZONE_API_KEY: "timezone-key",
    SHOW_MSL_MODE: String(scenario.variant === "msl"),
    ELMO_DRAFT_STORAGE: path.join(root, "storage/drafts"),
  };
  state = scenario.upstream ?? "up";
  execFileSync("php", ["scripts/install.php", scenario.keywords ? "complete" : "basic"], {
    cwd: root,
    env: environment,
    stdio: "pipe",
  });
  const php = spawn(
    "php",
    ["-d", "display_errors=0", "-d", `error_log=${root}/php.log`, "-S", `127.0.0.1:${port}`, "contract-router.php"],
    { cwd: root, env: { ...environment, PHP_CLI_SERVER_WORKERS: "2" }, stdio: "ignore" },
  );
  const answers = [];
  const cookies = {};
  const captured = {};
  try {
    await sleep(500);
    for (const step of scenario.steps) {
      if (step.upstream) {
        state = step.upstream;
        continue;
      }
      if (step.age) {
        age(root, step.age);
        continue;
      }
      const address = (step.address ?? `/api/v2${step.path}`).replace(/\{(\w+)\}/g, (_, name) => captured[name]);
      const headers = {};
      if (step.key) {
        headers["X-API-KEY"] = KEYS[step.key];
      }
      if (cookies[step.session]) {
        headers.Cookie = cookies[step.session];
      }
      const response = await fetch(`http://127.0.0.1:${port}${address}`, {
        method: step.method ?? "GET",
        headers,
        body: step.json === undefined ? step.text : JSON.stringify(step.json),
      });
      const cookie = response.headers.getSetCookie()[0];
      if (step.session && cookie) {
        cookies[step.session] = cookie.split(";")[0];
      }
      const text = await response.text();
      let body = text;
      try {
        body = text === "" ? null : JSON.parse(text);
      } catch {
        // Some answers are XML.
      }
      if (step.capture) {
        captured[step.capture] = body.id;
      }
      answers.push({
        request: `${step.method ?? "GET"} ${step.address ?? step.path}`,
        status: response.status,
        headers: Object.fromEntries(
          HEADERS.filter((name) => response.headers.has(name)).map((name) => [name, response.headers.get(name)]),
        ),
        body,
      });
    }
  } finally {
    php.kill();
    rmSync(root, { recursive: true, force: true });
  }
  const lines = answers.map((answer) => ` ${JSON.stringify(answer)}`).join(",\n");
  writeFileSync(path.join(contract, "answers", `${scenario.name}.json`), `[\n${lines}\n]\n`);
  console.log(`${scenario.name}: ${answers.length} answers`);
}

for (const scenario of scenarios) {
  if (wanted.length === 0 || wanted.includes(scenario.name)) {
    await run(scenario, 8290);
  }
}
standIn.close();
