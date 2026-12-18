// Animated eyes laid over a picture whose own eyes were painted out. Positions and
// sizes come in the picture's pixels, so they stay put at every window size.

export interface EyeSpec {
  /** centre x, centre y, width, height — in picture pixels */
  x: number;
  y: number;
  w: number;
  h: number;
}

export class Eyes {
  private nodes: HTMLElement[] = [];
  private gx = 0;
  private gy = 0;
  private timers: number[] = [];
  private blinking = false;
  private happyOn = false;
  private lastMove = 0;
  private off: [number, number] = [0, 0];
  private alive = true;
  private onMove: (e: PointerEvent) => void;

  constructor(private host: HTMLElement, specs: EyeSpec[], private W: number, H: number, private reach = 1) {
    for (const s of specs) {
      const e = document.createElement("i");
      e.className = "dx-eye";
      e.style.left = `${((s.x - s.w / 2) / W) * 100}%`;
      e.style.top = `${((s.y - s.h / 2) / H) * 100}%`;
      e.style.width = `${(s.w / W) * 100}%`;
      e.style.height = `${(s.h / H) * 100}%`;
      host.appendChild(e);
      this.nodes.push(e);
    }
    this.onMove = (ev) => this.lookAt(ev.clientX, ev.clientY);
    window.addEventListener("pointermove", this.onMove);
    this.scheduleBlink();
    this.scheduleIdle();
    this.apply();
  }

  /** Moves the eyes along with the picture (the picture's floating shifts them a little). */
  setOffset(dx: number, dy: number) {
    this.off = [dx, dy];
    this.apply();
  }

  happy(on: boolean) {
    this.happyOn = on;
    this.apply();
  }

  private lookAt(cx: number, cy: number) {
    if (!this.alive || !this.nodes.length) return;
    this.lastMove = performance.now();
    const r = this.nodes[0].getBoundingClientRect();
    const mx = r.left + r.width / 2;
    const my = r.top + r.height / 2;
    const dx = cx - mx;
    const dy = cy - my;
    const dist = Math.hypot(dx, dy) || 1;
    const k = Math.min(1, dist / 420);
    this.gx = (dx / dist) * k;
    this.gy = (dy / dist) * k * 0.7;
    this.apply();
  }

  private apply() {
    const scale = this.host.clientWidth / this.W;
    for (const n of this.nodes) {
      const w = parseFloat(n.style.width) / 100 * this.W;
      const px = (this.gx * w * 0.45 * this.reach + this.off[0]) * scale;
      const py = (this.gy * w * 0.35 * this.reach + this.off[1]) * scale;
      const sy = this.blinking ? 0.06 : this.happyOn ? 0.42 : 1;
      const sx = this.happyOn ? 1.25 : 1;
      n.style.transform = `translate(${px.toFixed(2)}px, ${py.toFixed(2)}px) scale(${sx}, ${sy})`;
      n.classList.toggle("happy", this.happyOn);
    }
  }

  private scheduleBlink() {
    const t = window.setTimeout(() => {
      if (!this.alive) return;
      this.blink(() => {
        // now and then a double blink
        if (Math.random() < 0.22) window.setTimeout(() => this.blink(), 160);
      });
      this.scheduleBlink();
    }, 2200 + Math.random() * 3200);
    this.timers.push(t);
  }

  private blink(done?: () => void) {
    this.blinking = true;
    this.apply();
    window.setTimeout(() => {
      this.blinking = false;
      this.apply();
      done?.();
    }, 120);
  }

  private scheduleIdle() {
    const t = window.setTimeout(() => {
      if (!this.alive) return;
      if (performance.now() - this.lastMove > 3500) {
        this.gx = (Math.random() * 2 - 1) * 0.8;
        this.gy = (Math.random() * 2 - 1) * 0.4;
        this.apply();
      }
      this.scheduleIdle();
    }, 1400 + Math.random() * 2600);
    this.timers.push(t);
  }

  destroy() {
    this.alive = false;
    this.timers.forEach((t) => clearTimeout(t));
    window.removeEventListener("pointermove", this.onMove);
    this.nodes.forEach((n) => n.remove());
  }
}
