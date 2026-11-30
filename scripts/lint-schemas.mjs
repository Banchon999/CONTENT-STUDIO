#!/usr/bin/env node
// Fails when a contract object allows unknown properties.
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative } from "node:path";

const dir = process.argv[2];
if (!dir) { console.error("usage: lint-schemas.mjs <dir>"); process.exit(2); }
const walk = (d) => readdirSync(d).flatMap((n) => {
  const p = join(d, n);
  return statSync(p).isDirectory() ? walk(p) : p.endsWith(".schema.json") ? [p] : [];
});

const problems = [];
const visit = (node, file, path) => {
  if (Array.isArray(node)) return node.forEach((n, i) => visit(n, file, `${path}/${i}`));
  if (!node || typeof node !== "object") return;
  const isObject = node.type === "object" || (node.properties && !node.type);
  if (isObject && node.additionalProperties !== false) {
    problems.push(`${relative(process.cwd(), file)}${path || "/"}: object must set "additionalProperties": false`);
  }
  for (const [k, v] of Object.entries(node)) visit(v, file, `${path}/${k}`);
};
for (const f of walk(dir)) visit(JSON.parse(readFileSync(f, "utf8")), f, "");
if (problems.length) { console.error(problems.join("\n")); process.exit(1); }
console.log(`lint-schemas: ok (${walk(dir).length} files)`);
