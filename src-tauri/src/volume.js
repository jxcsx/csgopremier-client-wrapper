// Injected into csgopremier.com before any page script runs.
// Scales every sound of the page (match found etc.) by the client's master volume.
// Covers <audio>/<video>/new Audio() and the Web Audio API.
// The client sets the volume via window.__cspSetVolume(volume 0..1, muted).
(() => {
  if (window.__cspVolumeInstalled) return;
  window.__cspVolumeInstalled = true;

  const KEY = "__csp_client_volume";
  let master = 1;
  let muted = false;
  try {
    const saved = JSON.parse(localStorage.getItem(KEY) || "null");
    if (saved) {
      master = Number(saved.v);
      muted = Boolean(saved.m);
    }
  } catch (_) {}
  const factor = () => (muted ? 0 : Math.max(0, Math.min(1, master)));

  // ---------- <audio>, <video>, new Audio() ----------
  const proto = HTMLMediaElement.prototype;
  const volDesc = Object.getOwnPropertyDescriptor(proto, "volume");
  const pageVolume = new WeakMap(); // volume the page itself wants
  const tracked = new Set(); // WeakRefs to all known media elements

  const track = (el) => {
    if (!pageVolume.has(el)) {
      pageVolume.set(el, volDesc.get.call(el));
      tracked.add(new WeakRef(el));
    }
  };
  const apply = (el) => {
    track(el);
    try {
      volDesc.set.call(el, pageVolume.get(el) * factor());
    } catch (_) {}
  };

  Object.defineProperty(proto, "volume", {
    configurable: true,
    enumerable: volDesc.enumerable,
    get() {
      return pageVolume.has(this) ? pageVolume.get(this) : volDesc.get.call(this);
    },
    set(v) {
      if (!(v >= 0 && v <= 1)) return volDesc.set.call(this, v); // same error as normal
      track(this);
      pageVolume.set(this, v);
      apply(this);
    },
  });

  const play = proto.play;
  proto.play = function (...args) {
    apply(this);
    return play.apply(this, args);
  };
  // autoplay elements that never call play()
  document.addEventListener("play", (e) => e.target instanceof HTMLMediaElement && apply(e.target), true);

  // ---------- Web Audio ----------
  const BaseCtx = window.BaseAudioContext || window.AudioContext || window.webkitAudioContext;
  const destDesc = BaseCtx && Object.getOwnPropertyDescriptor(BaseCtx.prototype, "destination");
  const masterGain = new WeakMap();
  const gains = new Set();
  if (destDesc && destDesc.get) {
    Object.defineProperty(BaseCtx.prototype, "destination", {
      configurable: true,
      enumerable: destDesc.enumerable,
      get() {
        const real = destDesc.get.call(this);
        if (typeof OfflineAudioContext !== "undefined" && this instanceof OfflineAudioContext) return real;
        let g = masterGain.get(this);
        if (!g) {
          g = this.createGain();
          g.gain.value = factor();
          g.connect(real);
          masterGain.set(this, g);
          gains.add(new WeakRef(g));
        }
        return g;
      },
    });
  }

  // ---------- called by the client ----------
  window.__cspSetVolume = (v, m) => {
    master = Number(v);
    muted = Boolean(m);
    try {
      localStorage.setItem(KEY, JSON.stringify({ v: master, m: muted }));
    } catch (_) {}
    for (const ref of tracked) {
      const el = ref.deref();
      el ? apply(el) : tracked.delete(ref);
    }
    document.querySelectorAll("audio,video").forEach(apply);
    for (const ref of gains) {
      const g = ref.deref();
      g ? (g.gain.value = factor()) : gains.delete(ref);
    }
  };
})();
