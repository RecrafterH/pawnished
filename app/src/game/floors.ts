import { RoomSize } from "../generated";
import duel from "../../../programs/pawnbound/maps/old_mint_duel.txt?raw";
import squad from "../../../programs/pawnbound/maps/old_mint_squad.txt?raw";
import full from "../../../programs/pawnbound/maps/old_mint_full.txt?raw";
import { Floor } from "./floor";

const FLOORS = { duel: new Floor(duel), squad: new Floor(squad), full: new Floor(full) };

/** The floor a room is played on. */
export function floorOf(room: RoomSize): Floor {
  if (room === RoomSize.Squad) return FLOORS.squad;
  return room === RoomSize.Full ? FLOORS.full : FLOORS.duel;
}
