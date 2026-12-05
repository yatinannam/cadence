// Builds the receiver into dist/ (index.html + main.js), which the host embeds (D-0023).
const result = await Bun.build({
  entrypoints: ["./src/main.ts"],
  outdir: "./dist",
  minify: true,
  target: "browser",
});
if (!result.success) {
  for (const log of result.logs) console.error(log);
  process.exit(1);
}
await Bun.write("./dist/index.html", Bun.file("./index.html"));
console.log(`built dist/: ${result.outputs.map((o) => o.path.split(/[\\/]/).pop()).join(", ")}, index.html`);

export {};
