// Installed before the presentation runs. Advance the DOM clock and decode each video at the same timestamp.
(() => {
  if (window !== top) return;
  const realTimer = window.setTimeout.bind(window), clearReal = window.clearTimeout.bind(window);
  const animate = Element.prototype.animate, nativePause = HTMLMediaElement.prototype.pause;
  const mediaTime = Object.getOwnPropertyDescriptor(HTMLMediaElement.prototype, "currentTime");
  const animations = new Map(), raf = new Map(), timers = new Map(), players = new Map();
  const manualPause = new WeakSet(), playerIds = new WeakMap(), errors = [];
  let now = 0, serial = 0, sections, plainIndex = 0;
  window.addEventListener("error", e => { if (e.message) errors.push(e.message); });
  function enroll(a) {
    const offset = Number(a.currentTime) || 0;
    a.pause();
    a.currentTime = offset;
    animations.set(a, { start: now - offset, last: offset });
    return a;
  }
  Element.prototype.animate = function (...args) { return enroll(animate.apply(this, args)); };
  window.requestAnimationFrame = fn => { raf.set(++serial, fn); return serial; };
  window.cancelAnimationFrame = id => raf.delete(id);
  Object.defineProperty(performance, "now", { value: () => now });
  function timer(fn, delay, repeat, args) {
    if (typeof fn !== "function") throw new Error("문자열 타이머를 지원하지 않습니다.");
    delay = Math.max(1, Number(delay) || 0);
    timers.set(++serial, { fn, due: now + delay, delay, repeat, args });
    return serial;
  }
  window.setTimeout = (fn, delay, ...args) => timer(fn, delay, false, args);
  window.setInterval = (fn, delay, ...args) => timer(fn, delay, true, args);
  window.clearTimeout = window.clearInterval = id => timers.delete(id);

  function start(el) {
    nativePause.call(el);
    manualPause.delete(el);
    if (!players.has(el)) players.set(el, { start: now, offset: mediaTime.get.call(el), rate: el.playbackRate });
    if (!playerIds.has(el)) playerIds.set(el, ++serial);
  }
  HTMLMediaElement.prototype.play = function () { start(this); return Promise.resolve(); };
  HTMLMediaElement.prototype.pause = function () { nativePause.call(this); manualPause.add(this); players.delete(this); };
  Object.defineProperty(HTMLMediaElement.prototype, "currentTime", {
    ...mediaTime, set(value) {
      mediaTime.set.call(this, value);
      if (players.has(this)) players.set(this, { start: now, offset: +value, rate: this.playbackRate });
    }
  });
  document.addEventListener("play", e => {
    if (e.target instanceof HTMLMediaElement && !manualPause.has(e.target)) start(e.target);
  }, true);
  function settleAnimations() {
    for (const a of document.getAnimations()) {
      if (!animations.has(a) && !["finished", "idle", "paused"].includes(a.playState)) enroll(a);
    }
    for (const [a, rec] of animations) {
      if (a.playState === "idle" || !a.effect) { animations.delete(a); continue; }
      if (Math.abs(a.currentTime - rec.last) > 0.01) rec.start = now - a.currentTime;
      const age = now - rec.start, end = a.effect.getComputedTiming().endTime;
      if (age + 1e-6 >= end) {
        a.finish();
        animations.delete(a);
      } else {
        a.currentTime = age;
        rec.last = age;
      }
    }
  }
  async function within(promise, src) {
    let id;
    try {
      return await Promise.race([promise, new Promise((_, reject) => {
        id = realTimer(() => reject(Error("리소스 응답 시간 초과 · " + src)), 12000);
      })]);
    } finally { clearReal(id); }
  }
  function rawSource(el) { return el.currentSrc || el.src || el.querySelector("source")?.src || el.getAttribute("srcset"); }
  async function ready(el) {
    const src = rawSource(el);
    if (!src) throw Error("미디어의 소스가 비어 있습니다.");
    try {
      if (el instanceof HTMLImageElement) { el.loading = "eager"; await within(el.decode(), src); }
      else if (el.readyState < 2) {
        if (el.error) throw Error(el.error.message);
        await within(new Promise((ok, no) => {
          const events = ["loadeddata","canplay","seeked","error"];
          function check() {
            if (el.readyState < 2 && !el.error) return;
            for (const e of events) el.removeEventListener(e, check);
            if (el.error) no(Error(el.error.message || "디코딩 실패")); else ok();
          }
          for (const e of events) el.addEventListener(e, check);
          el.preload = "auto";
          if (el.networkState === HTMLMediaElement.NETWORK_EMPTY) el.load();
          check();
        }), src);
      }
    } catch (e) { throw Error(src + " · " + e.message); }
  }
  async function prepare() {
    if (document.readyState === "loading") await within(new Promise(ok => document.addEventListener("DOMContentLoaded", ok, {once:true})), "HTML");
    sections = [...document.querySelectorAll(".deck > section:not([hidden]), .slides > section:not([hidden])")];
    if (!sections.length) sections = [...document.querySelectorAll("section:not([hidden])")].filter(s => !s.parentElement.closest("section"));
    if (!sections.length) sections = [document.body];
    const media = [...document.querySelectorAll("img,video,audio")].filter(el => !el.closest("[hidden]") && rawSource(el));
    await Promise.all(media.map(async el => {
      try { await ready(el); }
      catch (error) {
        const n = sections.findIndex(s => s.contains(el));
        throw Error((n >= 0 ? "원본 " + (n+1) + "장 · " : "") + error.message);
      }
    }));
    await document.fonts.ready;
    for (const el of media) {
      if (el.autoplay && !manualPause.has(el)) start(el);
      if (el instanceof HTMLVideoElement && el.poster) { const img = new Image(); img.src = el.poster; await ready(img); }
    }
    return { count: sections.length, address: location.href };
  }
  function index() {
    const parent = sections[0].parentElement, at = parent?.getAttribute("data-at");
    if (at !== null && at !== undefined && Number.isInteger(+at) && sections[+at]) return +at;
    const hash = /^#(\d+)$/.exec(location.hash);
    if (hash && sections[+hash[1]-1]) return +hash[1]-1;
    const active = sections.findIndex(s => s.matches(".on,.active,.present,[aria-current='true']"));
    return active >= 0 ? active : plainIndex;
  }
  const backgrounds = new Set();
  async function meta() {
    const current = sections[index()], box = current.getBoundingClientRect();
    const parent = current.parentElement?.getBoundingClientRect();
    const stage = parent && Math.abs(parent.width - box.width) < 2 && Math.abs(parent.height - box.height) < 2 ? parent : box;
    for (const el of [current, ...current.querySelectorAll("*")]) {
      if (el.closest("[hidden]")) continue;
      if (el.matches("img,video,audio") && rawSource(el)) await ready(el);
      for (const match of getComputedStyle(el).backgroundImage.matchAll(/url\("([^"]+)"\)/g)) {
        if (backgrounds.has(match[1])) continue;
        const img = new Image(); img.src = match[1]; await ready(img); backgrounds.add(match[1]);
      }
    }
    return { notes: (current.innerText || current.textContent || "").trim(),
      x: Math.max(0, stage.x + scrollX), y: Math.max(0, stage.y + scrollY) };
  }
  async function next() {
    const before = index(), scope = sections[before].parentElement || document.body;
    const markup = scope.outerHTML, effects = new Set(animations.keys()), sequence = serial;
    const updated = () => markup !== scope.outerHTML || [...animations.keys()].some(a => !effects.has(a)) || serial !== sequence;
    const event = new KeyboardEvent("keydown", { key:"ArrowRight", code:"ArrowRight", keyCode:39, bubbles:true, cancelable:true });
    document.dispatchEvent(event);
    await Promise.resolve();
    if (!event.defaultPrevented && index() === before && !updated()) {
      const box = sections[before].getBoundingClientRect();
      const x = Math.min(innerWidth-1, Math.max(0, box.x + box.width * .8)), y = Math.min(innerHeight-1, Math.max(0, box.y + box.height/2));
      (document.elementFromPoint(x,y) || sections[before]).dispatchEvent(new MouseEvent("click", { bubbles:true, cancelable:true, clientX:x, clientY:y }));
    }
    const changed = updated();
    await Promise.resolve();
    if (!changed && !event.defaultPrevented && before === index() && before+1 < sections.length) {
      const next = sections[before+1];
      if (!next.getClientRects().length || !next.checkVisibility({visibilityProperty:true, opacityProperty:true}))
        throw Error("원본 " + (before+2) + "장으로 진행할 수 없습니다. 오른쪽 방향키 또는 클릭 진행 방식이 필요합니다.");
      plainIndex = before+1;
      next.scrollIntoView({ behavior:"instant", block:"start" });
    }
    return index() !== before || changed;
  }
  async function tick(ms) {
    now = ms;
    if (innerWidth !== 1280 || innerHeight !== 720) throw Error("녹화 화면 크기가 바뀌었습니다. " + innerWidth + "×" + innerHeight);
    if (errors.length) throw Error(errors.join("\n"));
    settleAnimations();
    for (const [id, task] of [...timers]) {
      if (!timers.has(id) || task.due > now + 1e-6) continue;
      if (task.repeat) task.due += task.delay; else timers.delete(id);
      task.fn(...task.args);
    }
    const callbacks = [...raf]; raf.clear();
    for (const [,fn] of callbacks) fn(now);
    await Promise.resolve();
    settleAnimations();
    const audio = [];
    await Promise.all([...players].map(async ([el, rec]) => {
      if (el.readyState < 2) await ready(el);
      const duration = el.duration;
      if (!Number.isFinite(duration) || duration <= 0) throw Error("스트리밍 미디어의 길이를 읽을 수 없습니다. " + rawSource(el));
      if (el.playbackRate !== rec.rate) {
        rec.offset += (now - rec.start) * rec.rate / 1000; rec.start = now; rec.rate = el.playbackRate;
      }
      let value = Math.max(0, rec.offset + (now - rec.start) * rec.rate / 1000);
      const ended = !el.loop && value >= duration;
      value = el.loop ? value % duration : Math.min(value, Math.max(0,duration-.00001));
      if (!el.muted && el.volume > 0 && !ended) audio.push({ id:playerIds.get(el), src:rawSource(el), at:value, rate:rec.rate, gain:el.volume });
      if (el.seeking || Math.abs(mediaTime.get.call(el)-value) > .00002) {
        await within(new Promise(ok => {
          el.addEventListener("seeked", ok, {once:true}); mediaTime.set.call(el, value);
        }), rawSource(el));
      }
      if (ended) { players.delete(el); el.dispatchEvent(new Event("ended")); }
    }));
    await Promise.resolve();
    settleAnimations();
    return { index:index(), audio };
  }
  function schedule() {
    let remaining = 0;
    const periods = [];
    for (const [a,rec] of animations) {
      const timing = a.effect.getComputedTiming(), age = now - rec.start;
      if (Number.isFinite(timing.endTime)) remaining = Math.max(remaining, timing.endTime-age);
      else {
        remaining = Math.max(remaining, timing.delay-age);
        if (timing.duration > 0) periods.push(timing.duration * (timing.direction.startsWith("alternate") ? 2 : 1));
      }
    }
    for (const task of timers.values()) {
      if (task.repeat) periods.push(task.delay); else remaining = Math.max(remaining, task.due-now);
    }
    for (const [el,rec] of players) {
      if (el.loop) periods.push(el.duration*1000 / rec.rate);
      else remaining = Math.max(remaining, (el.duration-mediaTime.get.call(el))*1000 / rec.rate);
    }
    return { remaining: Math.max(0,remaining), periods:[...new Set(periods.map(Math.round))] };
  }
  Object.defineProperty(window, "__pptxMotion", {value:{prepare, tick, schedule, next, meta}});
})();
