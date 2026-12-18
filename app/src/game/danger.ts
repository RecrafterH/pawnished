import {
  Direction,
  DRAGON_REACH,
  GOLEM_REACH,
  Kind,
  MINTMASTER_REACH,
  WYRMLING_REACH,
  type Monster,
} from "../generated";
import { ahead, type Floor } from "./floor";

export type Tile = { x: number; y: number };

const WAYS = [Direction.Up, Direction.Right, Direction.Down, Direction.Left];

/** The tiles down a line from one, as far as it reaches or a wall stops it. */
export function ray(floor: Floor, from: Tile, way: Direction, reach: number): Tile[] {
  const tiles: Tile[] = [];
  let at = ahead(from.x, from.y, way);
  while (tiles.length < reach && !floor.isWall(at.x, at.y)) {
    tiles.push(at);
    at = ahead(at.x, at.y, way);
  }
  return tiles;
}

/**
 * The floor a monster that has taken aim is about to strike, as the program
 * works it out, for those whose blow covers more than a tile: the
 * Mintmaster's hammer, a Wyrmling's fire, a Gold Golem's cross and the
 * Dragon's three lines.
 */
export function danger(floor: Floor, monster: Monster, aim: Direction): Tile[] {
  switch (monster.kind) {
    case Kind.Mintmaster: {
      const tiles: Tile[] = [];
      for (let dy = -MINTMASTER_REACH; dy <= MINTMASTER_REACH; dy++) {
        const across = MINTMASTER_REACH - Math.abs(dy);
        for (let dx = -across; dx <= across; dx++) {
          const at = { x: monster.x + dx, y: monster.y + dy };
          if (!floor.isWall(at.x, at.y)) tiles.push(at);
        }
      }
      return tiles;
    }
    case Kind.Wyrmling:
      return ray(floor, monster, aim, WYRMLING_REACH);
    case Kind.Golem:
      return WAYS.flatMap((way) => ray(floor, monster, way, GOLEM_REACH));
    case Kind.Dragon: {
      const sides = WAYS.filter((way) => way % 2 !== aim % 2)
        .map((side) => ahead(monster.x, monster.y, side))
        .filter((side) => !floor.isWall(side.x, side.y));
      return [monster, ...sides].flatMap((from) => ray(floor, from, aim, DRAGON_REACH));
    }
    default:
      return [];
  }
}
