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
export function floorOf(map: string): Floor {
  let floor = built.get(map);
  if (!floor) built.set(map, (floor = new Floor(FLOORS.get(map)!)));
  return floor;
}
