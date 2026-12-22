// Builds the user interface into dist/.
//
//   dist/app-<hash>/   program, style sheet and fonts; the name changes with the content
//   dist/icons, logos  files with fixed addresses
//   dist/build.json    tells the server which app-<hash> belongs to this build
//
// All addresses inside are relative, so the result works under every path.
//
// Usage: node scripts/build-web.mjs [--dev]

import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { cpSync, mkdirSync, readFileSync, readdirSync, renameSync, rmSync, statSync, writeFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";
import { brotliCompressSync, constants, gzipSync } from "node:zlib";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const dist = join(root, "dist");
const staging = join(root, "target", "web");
const dev = process.argv.includes("--dev");
const profile = dev ? "dev" : "wasm-release";

function run(command, args, options = {}) {
  console.log(`> ${command.split(/[\\/]/).at(-1)} ${args.join(" ")}`);
  execFileSync(command, args, { cwd: root, stdio: "inherit", ...options });
}

function bin(name) {
  return join(root, "node_modules", ".bin", process.platform === "win32" ? `${name}.cmd` : name);
}

function runBin(name, args) {
  // Windows starts .cmd files only through a shell.
  run(bin(name), args, { shell: process.platform === "win32" });
}

function files(directory) {
  return readdirSync(directory, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile())
    .map((entry) => join(entry.parentPath, entry.name))
    .sort();
}

/** The generated JavaScript only fits a program built with the same version. */
function checkWasmBindgen() {
  const lock = readFileSync(join(root, "Cargo.lock"), "utf8");
  const wanted = lock.match(/name = "wasm-bindgen"\r?\nversion = "([^"]+)"/)[1];
  let found = "";
  try {
    found = execFileSync("wasm-bindgen", ["--version"], { encoding: "utf8" }).trim().split(" ")[1];
  } catch {
    // Reported below.
  }
  if (found !== wanted) {
    console.error(
      `wasm-bindgen ${wanted} is needed, found ${found || "none"}. Install it with:\n` +
        `  cargo install wasm-bindgen-cli --version ${wanted} --locked`,
    );
    process.exit(1);
  }
}

checkWasmBindgen();
rmSync(staging, { recursive: true, force: true });
mkdirSync(join(staging, "fonts"), { recursive: true });

run("cargo", [
  ...["build", "--locked", "-p", "relmo-web", "--target", "wasm32-unknown-unknown", "--profile", profile],
  // Not where CARGO_TARGET_DIR says, or the next step would find an old program.
  ...["--target-dir", join(root, "target")],
]);
run("wasm-bindgen", [
  "--target", "web",
  "--no-typescript",
  "--out-dir", staging,
  join(root, "target", "wasm32-unknown-unknown", dev ? "debug" : profile, "relmo-web.wasm"),
]);

const wasm = join(staging, "relmo-web_bg.wasm");
if (!dev) {
  const optimised = `${wasm}.opt`;
  runBin("wasm-opt", [
    "-Oz",
    "--enable-bulk-memory",
    "--enable-bulk-memory-opt",
    "--enable-multivalue",
    "--enable-mutable-globals",
    "--enable-nontrapping-float-to-int",
    "--enable-reference-types",
    "--enable-sign-ext",
    wasm,
    "-o", optimised,
  ]);
  renameSync(optimised, wasm);
}

runBin("tailwindcss", [
  "-i", join("crates", "relmo-web", "styles", "relmo.css"),
  "-o", join(staging, "relmo.css"),
  ...(dev ? [] : ["--minify"]),
]);

const fonts = join(root, "node_modules", "@fontsource-variable", "source-sans-3");
for (const subset of ["latin", "latin-ext"]) {
  cpSync(
    join(fonts, "files", `source-sans-3-${subset}-wght-normal.woff2`),
    join(staging, "fonts", `source-sans-3-${subset}.woff2`),
  );
}
cpSync(join(fonts, "LICENSE"), join(staging, "fonts", "LICENSE"));

const hash = createHash("sha256");
for (const file of files(staging)) {
  hash.update(relative(staging, file).replaceAll("\\", "/")).update("\0").update(readFileSync(file));
}
const name = `app-${hash.digest("hex").slice(0, 12)}`;

rmSync(dist, { recursive: true, force: true });
cpSync(staging, join(dist, name), { recursive: true });
cpSync(join(root, "static"), dist, { recursive: true });

for (const file of files(join(dist, name))) {
  if (/\.(js|wasm|css)$/.test(file)) {
    const content = readFileSync(file);
    writeFileSync(`${file}.gz`, gzipSync(content, { level: 9 }));
    if (!dev) {
      const params = { [constants.BROTLI_PARAM_QUALITY]: 11, [constants.BROTLI_PARAM_SIZE_HINT]: content.length };
      writeFileSync(`${file}.br`, brotliCompressSync(content, { params }));
    }
  }
}
writeFileSync(join(dist, "build.json"), `${JSON.stringify({ assets: name })}\n`);

const size = (file) => `${Math.round(statSync(file).size / 1024)} kB`;
const program = join(dist, name, "relmo-web_bg.wasm");
console.log(`dist/${name}: program ${size(program)}, ${size(`${program}.${dev ? "gz" : "br"}`)} compressed`);
