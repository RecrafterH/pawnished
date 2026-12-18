import type { Drawn } from "../chain/lobbies";
import { Floor } from "./floor";

/** Every map the program is built with, by the name of its file. */
const texts = import.meta.glob<string>("../../../programs/pawnished/maps/*.txt", {
  query: "?raw",
  import: "default",
  eager: true,
});
const FLOORS = new Map(
  Object.entries(texts).map(([path, text]) => [path.slice(path.lastIndexOf("/") + 1, -4), text]),
);
const built = new Map<string, Floor>();

/** The floor of a map, as `mapOf` names it. */
export function floorOf({ name, gate }: Drawn): Floor {
  const key = `${name} ${gate}`;
  let floor = built.get(key);
  if (!floor) built.set(key, (floor = new Floor(FLOORS.get(name)!, gate)));
  return floor;
}
