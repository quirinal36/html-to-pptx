(async () => {
  const nextFrame = () => new Promise(resolve => requestAnimationFrame(resolve));
  const within = (promise, name) => new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error(name + "을(를) 여는 시간이 초과됐습니다.")), 8000);
    promise.then(resolve, reject).finally(() => clearTimeout(timer));
  });
  if (document.readyState === "loading") {
    await within(new Promise(resolve => document.addEventListener("DOMContentLoaded", resolve, { once: true })), "HTML");
  }
  await within(document.fonts.ready, "웹폰트");
  await nextFrame();
  const sections = [...document.querySelectorAll(".deck > section:not([hidden]), .slides > section:not([hidden])")];
  if (!sections.length) {
    sections.push(...[...document.querySelectorAll("section:not([hidden])")].filter(s => !s.parentElement.closest("section")));
  }
  const cover = sections[0] || document.body;
  const stage = cover === document.body
    ? { x: 0, y: 0, width: innerWidth, height: innerHeight }
    : cover.getBoundingClientRect();
  if (!stage.width || !stage.height) throw new Error("첫 장면의 크기를 읽을 수 없습니다.");
  const rect = r => ({ x: r.left - stage.x, y: r.top - stage.y, w: r.width, h: r.height });
  const intersects = r => r.width > 0 && r.height > 0 && r.left < stage.x + stage.width &&
    r.right > stage.x && r.top < stage.y + stage.height && r.bottom > stage.y;
  const otherSections = new Set(sections.slice(1));
  function visible(el) {
    if (!el.checkVisibility({ opacityProperty: true, visibilityProperty: true })) return false;
    for (let p = el; p; p = p.parentElement) if (otherSections.has(p)) return false;
    return intersects(el.getBoundingClientRect());
  }
  function openImage(src) {
    const img = new Image();
    img.src = src;
    return within(img.decode(), src).then(() => img);
  }
  async function readyVideo(video) {
    if (video.readyState >= 2) return;
    if (video.error) throw new Error("동영상 디코딩 실패");
    await within(new Promise((resolve, reject) => {
      video.addEventListener("loadeddata", resolve, { once: true });
      video.addEventListener("error", () => reject(new Error("동영상 디코딩 실패")), { once: true });
      video.preload = "auto";
      video.load();
    }), video.getAttribute("src") || "동영상");
  }
  function png(image, width, height) {
    const canvas = document.createElement("canvas");
    canvas.width = width;
    canvas.height = height;
    canvas.getContext("2d").drawImage(image, 0, 0, width, height);
    return canvas.toDataURL("image/png");
  }
  function fit(el, iw, ih) {
    const style = getComputedStyle(el);
    const box = rect(el.getBoundingClientRect());
    const [px, py] = style.objectPosition.split(/\s+/);
    function offset(token, space) {
      if (token?.endsWith("px")) return parseFloat(token);
      return space * (token?.endsWith("%") ? parseFloat(token) / 100 : 0.5);
    }
    let crop = [0, 0, 0, 0];
    if (style.objectFit !== "fill") {
      const scale = style.objectFit === "cover" ? Math.max(box.w / iw, box.h / ih)
        : style.objectFit === "none" ? 1 : Math.min(box.w / iw, box.h / ih, style.objectFit === "scale-down" ? 1 : Infinity);
      const w = iw * scale, h = ih * scale;
      const x = offset(px, box.w - w), y = offset(py, box.h - h);
      const left = Math.max(0, x), top = Math.max(0, y);
      const right = Math.min(box.w, x + w), bottom = Math.min(box.h, y + h);
      crop = [(left - x) / w, (top - y) / h, (w + x - right) / w, (h + y - bottom) / h];
      box.x += left; box.y += top; box.w = right - left; box.h = bottom - top;
    }
    return { box, crop };
  }
  const errors = new Set();
  for (const link of document.querySelectorAll('link[rel~="stylesheet"]')) {
    if (!link.disabled && !link.sheet && (!link.media || matchMedia(link.media).matches)) {
      errors.add("스타일시트 · " + link.getAttribute("href"));
    }
  }
  for (const font of document.fonts) if (font.status === "error") errors.add("글꼴 · " + font.family);
  await nextFrame();
  const elements = [document.body, ...document.body.querySelectorAll("*")].filter(visible);
  const layers = [];
  const media = [];
  const checkedBackgrounds = new Set();
  const measure = document.createElement("canvas").getContext("2d");
  const paintOrder = new Map(elements.map((el, i) => [el, i]));
  function z(el) {
    let value = 0;
    for (let p = el; p; p = p.parentElement) {
      const index = getComputedStyle(p).zIndex;
      if (index !== "auto" && Number.isFinite(+index)) value = +index;
    }
    return value;
  }
  for (const el of elements) {
    const style = getComputedStyle(el);
    for (const match of style.backgroundImage.matchAll(/url\("([^"]+)"\)/g)) {
      const url = match[1];
      if (checkedBackgrounds.has(url)) continue;
      checkedBackgrounds.add(url);
      try { await openImage(url); } catch { errors.add("배경 이미지 · " + url); }
    }
    if (el instanceof HTMLImageElement || el instanceof HTMLVideoElement) {
      const video = el instanceof HTMLVideoElement;
      const raw = el.getAttribute("src") || el.querySelector("source")?.getAttribute("src") || el.getAttribute("srcset") || "";
      const src = el.currentSrc || el.src;
      try {
        if (video) {
          await readyVideo(el);
          el.pause();
          let poster = el.poster;
          if (poster) {
            try {
              const image = await openImage(poster);
              if (!/\.(png|jpe?g)(?:[?#]|$)/i.test(poster) && !/^data:image\/(png|jpeg);base64,/i.test(poster)) {
                poster = png(image, image.naturalWidth, image.naturalHeight);
              }
            } catch { throw new Error("포스터 · " + el.getAttribute("poster")); }
          } else {
            poster = png(el, el.videoWidth, el.videoHeight);
          }
          layers.push({ kind: "video", src: el.currentSrc || src, poster, autoplay: el.autoplay, looped: el.loop,
            volume: el.muted ? 0 : el.volume, duration: el.duration, ...fit(el, el.videoWidth, el.videoHeight), z: z(el), order: paintOrder.get(el) });
        } else {
          await within(el.decode(), raw);
          const original = /\.(png|jpe?g)(?:[?#]|$)/i.test(src) || /^data:image\/(png|jpeg);base64,/i.test(src);
          layers.push({ kind: "image", src: original ? src : png(el, el.naturalWidth, el.naturalHeight),
            ...fit(el, el.naturalWidth, el.naturalHeight), z: z(el), order: paintOrder.get(el) });
        }
        media.push(el);
      } catch (err) {
        errors.add((video ? "동영상" : "이미지") + " · " + raw + " (" + err.message + ")");
      }
      continue;
    }
    if (!(el instanceof HTMLElement) || ["STYLE", "SCRIPT", "NOSCRIPT"].includes(el.tagName)) continue;
    for (const node of el.childNodes) {
      if (node.nodeType !== Node.TEXT_NODE || !node.textContent.trim()) continue;
      const range = document.createRange();
      range.selectNodeContents(node);
      const boxes = [...range.getClientRects()].filter(intersects);
      if (!boxes.length) continue;
      const color = style.color.match(/[\d.]+/g) || [0, 0, 0];
      const text = node.textContent.replace(/\s+/g, " ").trim();
      const box = rect(range.getBoundingClientRect());
      if (boxes.length === 1) {
        // Some viewers wrap even a no-wrap textbox when substituting a wider Korean font.
        measure.font = style.fontStyle + " " + style.fontWeight + " " + style.fontSize + " sans-serif";
        const em = parseFloat(style.fontSize);
        const fullWidth = Array.from(text).reduce((width, ch) => width +
          (/[\p{Unified_Ideograph}\p{Script=Hangul}\p{Script=Katakana}\p{Script=Hiragana}]/u.test(ch) ? em : measure.measureText(ch).width), 0);
        box.w = Math.max(box.w, measure.measureText(text).width, fullWidth) + em * 0.6;
      }
      layers.push({ kind: "text", text, box,
        font: style.fontFamily.split(",")[0].trim().replace(/^["']|["']$/g, ""),
        size: parseFloat(style.fontSize), bold: parseInt(style.fontWeight) >= 600, italic: style.fontStyle === "italic",
        color: color.slice(0, 3).map(Number), spacing: parseFloat(style.letterSpacing) || 0, wrap: boxes.length > 1,
        z: z(el), order: paintOrder.get(el) });
    }
  }
  if (errors.size) throw new Error("표지에서 열 수 없는 파일이 있습니다.\n" + [...errors].join("\n") +
    "\n이미지·영상·글꼴을 포함하는 프로젝트 폴더를 다시 선택하세요.");
  const fonts = [];
  const seenSheets = new Set();
  const loaded = new Set(performance.getEntriesByType("resource").map(entry => entry.name));
  function collectFonts(sheet) {
    if (seenSheets.has(sheet)) return;
    seenSheets.add(sheet);
    for (const rule of sheet.cssRules) {
      if (rule instanceof CSSImportRule && rule.styleSheet) collectFonts(rule.styleSheet);
      if (!(rule instanceof CSSFontFaceRule)) continue;
      const family = rule.style.fontFamily.replace(/^["']|["']$/g, "");
      if (!layers.some(layer => layer.kind === "text" && layer.font === family)) continue;
      const urls = [...rule.style.getPropertyValue("src").matchAll(/url\(["']?([^"')]+)["']?\)/g)]
        .map(match => new URL(match[1], sheet.href || document.baseURI).href);
      const src = urls.find(url => loaded.has(url));
      if (src) fonts.push({ family, src, bold: parseInt(rule.style.fontWeight.split(/\s+/).at(-1)) >= 600 || rule.style.fontWeight === "bold",
        italic: rule.style.fontStyle === "italic" });
    }
  }
  for (const sheet of document.styleSheets) collectFonts(sheet);
  // Only the remaining CSS artwork goes in the background; editable foreground objects are added by Rust.
  for (const el of media) el.style.setProperty("opacity", "0", "important");
  const mask = document.createElement("style");
  mask.textContent = "body, body * { -webkit-text-fill-color:transparent!important; text-shadow:none!important }";
  document.head.append(mask);
  await nextFrame();
  return { address: location.href, x: stage.x + scrollX, y: stage.y + scrollY, width: stage.width, height: stage.height,
    scenes: sections.length || 1, fonts, layers: layers.sort((a, b) => a.z - b.z || a.order - b.order) };
})()
