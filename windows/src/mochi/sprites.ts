// The real DeX pictures: the wizard (face with its eyes painted out, so the eyes can
// move) and the four coloured hats. They are cut from the design, not redrawn.

export type HatKey = "green" | "purple" | "red" | "pink";

/** Measurements of wizard.png (its own pixels). */
export const WIZ = {
  w: 244, h: 230,
  /** centre and radius of the face */
  fx: 146, fy: 153, fr: 46,
  /** distance of each eye from the middle of the face, and the eye's size */
  eyeDx: 18.5, eyeW: 10.5, eyeH: 28,
};

const cache = new Map<string, HTMLImageElement>();

function load(name: string): HTMLImageElement {
  let img = cache.get(name);
  if (!img) {
    img = new Image();
    img.src = `/dex/${name}.png`;
    img.decoding = "async";
    cache.set(name, img);
  }
  return img;
}

export const wizardImg = () => load("wizard");
export const hatImg = (k: HatKey) => load(`hat-${k}`);

export function ready(img: HTMLImageElement): boolean {
  return img.complete && img.naturalWidth > 0;
}

/** Warm the cache at start so nothing pops in. */
export function preloadSprites() {
  wizardImg();
  (["green", "purple", "red", "pink"] as HatKey[]).forEach(hatImg);
}

/** Which hat belongs to which pill. Colours without a hat of their own are turned from the red one. */
const BY_ID: Record<string, HatKey> = {
  integration_whatsapp: "green",
  integration_vercel: "purple",
  integration_github: "red",
  integration_instagram: "pink",
  integration_resend: "green",
};

export function hatFor(id: string): HatKey | null {
  return BY_ID[id] ?? null;
}

/** For a hat that is none of the four: how far to turn the red one (degrees), or grey. */
export function hatTurn(hex: string): { deg: number; grey: boolean } {
  const v = parseInt(hex.replace("#", ""), 16);
  const r = ((v >> 16) & 255) / 255, g = ((v >> 8) & 255) / 255, b = (v & 255) / 255;
  const mx = Math.max(r, g, b), mn = Math.min(r, g, b);
  const d = mx - mn;
  if (d < 0.12) return { deg: 0, grey: true };
  let hue = 0;
  if (mx === r) hue = ((g - b) / d) % 6;
  else if (mx === g) hue = (b - r) / d + 2;
  else hue = (r - g) / d + 4;
  hue = (hue * 60 + 360) % 360;
  return { deg: hue - 355, grey: false };
}
