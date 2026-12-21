// Writes the typed program client in src/generated from the IDL that
// `anchor build` leaves in target/idl.
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { createFromRoot } from "codama";
import { rootNodeFromAnchor } from "@codama/nodes-from-anchor";
import { renderVisitor } from "@codama/renderers-js";

const idl = fileURLToPath(new URL("../../target/idl/pawnished.json", import.meta.url));
const app = fileURLToPath(new URL("..", import.meta.url));

const program = JSON.parse(readFileSync(idl, "utf8"));
const codama = createFromRoot(rootNodeFromAnchor(program));
await codama.accept(
  renderVisitor(app, { generatedFolder: "src/generated", syncPackageJson: false }),
);

// The client drops the program's reasons from a production build, and the
// page shows them to players, so they are written out where every build keeps them.
const reasons = Object.fromEntries(program.errors.map(({ code, msg }) => [code, msg]));
writeFileSync(
  new URL("../src/generated/reasons.ts", import.meta.url),
  `/** Why the program turned something down, by its error code. Written by scripts/generate.mjs. */
export const REASONS: Record<number, string> = ${JSON.stringify(reasons, null, 2)};
`,
);
