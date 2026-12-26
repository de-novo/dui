import fs from "node:fs";
const [root, out] = process.argv.slice(2);
const read = file => JSON.parse(fs.readFileSync(file, "utf8"));
const jobs = [];
for (const { id, name, width, height, text } of read(out + "/sdk/runs.json")) {
  const input = name === "short" || name === "end" ? "end" : "middle";
  const model = read(root + "/" + width + "-" + input + ".json");
  const label = model.components[0].root.children[0].children[0].children[0];
  label.children[0].parts[0].value = text;
  if (name === "short") {
    label.style = label.style.filter(d => d.property !== "truncationPosition");
    label.style.find(d => d.property === "inlineTruncation").value.value = "clip";
  }
  const file = out + "/models/" + id + ".json";
  fs.writeFileSync(file, JSON.stringify(model));
  for (const scale of [1, 2]) {
    jobs.push([file, out + "/STAGE/" + id + "-" + scale + ".png", width, height, scale, scale].join("\t"));
  }
}
for (const stage of ["before", "after"]) {
  fs.writeFileSync(out + "/" + stage + ".tsv", jobs.join("\n").replaceAll("/STAGE/", "/" + stage + "/") + "\n");
}
