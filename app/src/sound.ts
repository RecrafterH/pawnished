/**
 * Where a sound is, in each form it comes in: Ogg Vorbis first, as it is
 * the better of the two, then AAC for the browsers that play no Ogg. The
 * game's loader takes the first one the browser can play.
 */
export function soundFiles(key: string): string[] {
  // Under the loader's base address, which is the site's root.
  return ["ogg", "m4a"].map((form) => `assets/sound/${key}.${form}`);
}

/** The one form of a sound this browser plays, for a plain audio element. */
export function soundFile(key: string): string {
  const [ogg, m4a] = soundFiles(key);
  return `/${new Audio().canPlayType('audio/ogg; codecs="vorbis"') ? ogg : m4a}`;
}
