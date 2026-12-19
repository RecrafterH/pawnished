import type { Frame, Room } from "./compose";
import kit from "./kit.json";

/**
 * What the map builder wrote down for the page: the frames, and for each
 * dungeon the rooms its maps are put together from, which room goes where
 * on each of those maps, and the maps of every size in the program's
 * order, each with the place its gate stands in.
 */
export const KIT = kit as unknown as {
  frames: Record<string, Frame>;
  dungeons: Record<
    string,
    {
      rooms: Record<string, Room>;
      layouts: Record<string, { frame: string; rooms: string[] }>;
      maps: Record<"small" | "middle" | "large", [name: string, gate: number][]>;
    }
  >;
};
