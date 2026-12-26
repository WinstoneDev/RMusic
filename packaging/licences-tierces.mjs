// Rassemble les licences des dépendances Rust livrées pour une cible.
// Usage : node packaging/licences-tierces.mjs <cible> <fichier de sortie>
import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";

const [target, output] = process.argv.slice(2);
if (!target || !output) throw new Error("Cible et fichier de sortie obligatoires.");

const metadata = JSON.parse(execFileSync("cargo", [
  "metadata", "--locked", "--format-version", "1",
  "--filter-platform", target, "--manifest-path", "src-tauri/Cargo.toml",
], { maxBuffer: 256 * 1024 * 1024 }));

const sections = metadata.packages
  .filter((pkg) => pkg.source)
  .sort((a, b) => a.name.localeCompare(b.name))
  .map((pkg) => {
    const root = dirname(pkg.manifest_path);
    const texts = readdirSync(root)
      .filter((name) => /^(licen[cs]e|copying|notice|copyright|unlicense)/i.test(name))
      .map((name) => join(root, name))
      .filter((file) => statSync(file).isFile())
      .map((file) => readFileSync(file, "utf8").trim());
    return [
      `${pkg.name} ${pkg.version}`,
      `Licence : ${pkg.license ?? "voir le texte ci-dessous"}`,
      `Source : https://crates.io/crates/${pkg.name}/${pkg.version}`,
      ...texts,
    ].join("\n\n");
  });

const separator = `\n\n${"=".repeat(72)}\n\n`;
writeFileSync(output, `Composants tiers distribués avec RMusic${separator}${sections.join(separator)}\n`);
console.log(`${sections.length} composants`);
