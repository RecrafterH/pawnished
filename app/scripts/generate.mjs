// Writes the typed program client in src/generated from the IDL that
// `anchor build` leaves in target/idl.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { createFromRoot } from "codama";
import { rootNodeFromAnchor } from "@codama/nodes-from-anchor";
import { renderVisitor } from "@codama/renderers-js";

const idl = fileURLToPath(new URL("../../target/idl/pawnbound.json", import.meta.url));
const app = fileURLToPath(new URL("..", import.meta.url));

const codama = createFromRoot(rootNodeFromAnchor(JSON.parse(readFileSync(idl, "utf8"))));
await codama.accept(
  renderVisitor(app, { generatedFolder: "src/generated", syncPackageJson: false }),
);
