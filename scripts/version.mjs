// Versión del programa (etapa 1.8, D31). La versión vive en cinco archivos y
// tienen que coincidir; este script los cambia juntos y los revisa.
//
//   node scripts/version.mjs 0.2.0            cambia la versión en todos
//   node scripts/version.mjs --check 0.2.0    revisa que todo esté listo para publicar la 0.2.0
//   node scripts/version.mjs --notes 0.2.0    escribe las notas de la 0.2.0 sacadas de CHANGELOG.md
//
// Lo usa también la GitHub Action que publica cada versión (release.yml).
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const file = (p) => join(root, p);
const read = (p) => readFileSync(file(p), "utf8");
const SEMVER = /^\d+\.\d+\.\d+$/;

function fail(message) {
  console.error(`ERROR: ${message}`);
  process.exit(1);
}

/** Versión que dice cada archivo. */
function current() {
  const lock = JSON.parse(read("package-lock.json"));
  return {
    "package.json": JSON.parse(read("package.json")).version,
    "package-lock.json": lock.version,
    "src-tauri/tauri.conf.json": JSON.parse(read("src-tauri/tauri.conf.json")).version,
    "src-tauri/Cargo.toml": read("src-tauri/Cargo.toml").match(/^\[package\][^[]*?^version = "([^"]+)"/m)?.[1],
    "src-tauri/Cargo.lock": read("src-tauri/Cargo.lock").match(/name = "pos-abarrotes"\nversion = "([^"]+)"/)?.[1],
  };
}

/** Sección `## X.Y.Z ...` de CHANGELOG.md, sin el título. */
function notes(version) {
  const lines = read("CHANGELOG.md").split(/\r?\n/);
  const start = lines.findIndex((l) => new RegExp(`^## ${version.replaceAll(".", "\\.")}(\\s|$)`).test(l));
  if (start < 0) return null;
  const rest = lines.slice(start + 1);
  const end = rest.findIndex((l) => l.startsWith("## "));
  return (end < 0 ? rest : rest.slice(0, end)).join("\n").trim();
}

function setVersion(version) {
  const pkg = JSON.parse(read("package.json"));
  pkg.version = version;
  writeFileSync(file("package.json"), JSON.stringify(pkg, null, 2) + "\n");

  const lock = JSON.parse(read("package-lock.json"));
  lock.version = version;
  if (lock.packages?.[""]) lock.packages[""].version = version;
  writeFileSync(file("package-lock.json"), JSON.stringify(lock, null, 2) + "\n");

  const conf = JSON.parse(read("src-tauri/tauri.conf.json"));
  conf.version = version;
  writeFileSync(file("src-tauri/tauri.conf.json"), JSON.stringify(conf, null, 2) + "\n");

  writeFileSync(
    file("src-tauri/Cargo.toml"),
    read("src-tauri/Cargo.toml").replace(/^(\[package\][^[]*?^version = )"[^"]+"/m, `$1"${version}"`),
  );
  writeFileSync(
    file("src-tauri/Cargo.lock"),
    read("src-tauri/Cargo.lock").replace(/(name = "pos-abarrotes"\nversion = )"[^"]+"/, `$1"${version}"`),
  );
}

function check(version) {
  const problems = [];
  for (const [path, v] of Object.entries(current())) {
    if (v !== version) problems.push(`${path} dice ${v ?? "(no se encontró)"} y la etiqueta es v${version}.`);
  }
  if (problems.length) problems.push(`Corre: node scripts/version.mjs ${version}`);
  const pubkey = JSON.parse(read("src-tauri/tauri.conf.json")).plugins?.updater?.pubkey ?? "";
  if (!pubkey.trim()) {
    problems.push("Falta la llave pública en plugins.updater.pubkey de src-tauri/tauri.conf.json (ver docs/06).");
  }
  const n = notes(version);
  if (n === null) problems.push(`CHANGELOG.md no tiene una sección "## ${version}".`);
  else if (/sin publicar/i.test(read("CHANGELOG.md").split(/\r?\n/).find((l) => l.startsWith(`## ${version}`)) ?? "")) {
    problems.push(`En CHANGELOG.md, cambia "## ${version} (sin publicar)" por la fecha de hoy.`);
  }
  if (problems.length) fail(`No se puede publicar la ${version}:\n- ${problems.join("\n- ")}`);
  console.log(`Todo listo para publicar la ${version}.`);
}

const [flag, value] = process.argv.slice(2);
const version = (flag?.startsWith("--") ? value : flag)?.replace(/^v/, "");
if (!version || !SEMVER.test(version)) {
  fail("Escribe la versión así: node scripts/version.mjs 0.2.0 (o con --check / --notes).");
}
if (flag === "--check") check(version);
else if (flag === "--notes") {
  const n = notes(version);
  if (n === null) fail(`CHANGELOG.md no tiene una sección "## ${version}".`);
  console.log(n);
} else if (flag?.startsWith("--")) fail(`No conozco la opción ${flag}.`);
else {
  setVersion(version);
  const after = current();
  if (Object.values(after).some((v) => v !== version)) fail(`No se pudo cambiar en todos: ${JSON.stringify(after)}`);
  console.log(`Versión cambiada a ${version} en ${Object.keys(after).join(", ")}.`);
  console.log(`Falta: poner en CHANGELOG.md la sección "## ${version} (fecha)" con lo que cambió.`);
}
