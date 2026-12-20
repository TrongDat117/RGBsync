"use strict";
/* RGBsync - giao dien. Goi Python qua window.pywebview.api.* */

const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];
const SWATCHES = ["#FF2000", "#FF6A13", "#FFC400", "#3DDC97", "#00E5FF", "#00A2FF", "#3B5BFF", "#8B5CF6", "#FF2E63", "#FFFFFF"];

let cfg = null;
let state = {};
let devHeaders = [];               // cong ARGB co that tren main
const hist = { cpu_temp: [], cpu_load: [], gpu_temp: [], gpu_load: [] };

/* --------------------------------------------------------------- API --- */
function api() { return window.pywebview && window.pywebview.api; }
function whenReady() {
  return new Promise(res => {
    if (api()) return res();
    window.addEventListener("pywebviewready", () => res(), { once: true });
  });
}

let pending = {}, pendTimer = null;
function deepMerge(a, b) {
  for (const k in b) {
    if (b[k] && typeof b[k] === "object" && !Array.isArray(b[k])) { a[k] = deepMerge(a[k] || {}, b[k]); }
    else a[k] = b[k];
  }
  return a;
}
function patch(p, now = false) {
  deepMerge(cfg, JSON.parse(JSON.stringify(p)));
  deepMerge(pending, p);
  renderControls();
  clearTimeout(pendTimer);
  pendTimer = setTimeout(flush, now ? 0 : 90);
}
async function flush() {
  const p = pending; pending = {};
  if (Object.keys(p).length && api()) await api().update(p);
}
function setPath(path, val) {
  const keys = path.split("."); const p = {}; let o = p;
  keys.slice(0, -1).forEach(k => { o = o[k] = {}; });
  o[keys[keys.length - 1]] = val;
  patch(p);
}

function toast(msg, err = false) {
  const t = $("#toast"); t.textContent = msg; t.classList.toggle("err", err); t.classList.add("show");
  clearTimeout(t._h); t._h = setTimeout(() => t.classList.remove("show"), 2600);
}

/* --------------------------------------------------------- dung UI --- */
function buildSwatches() {
  $$(".swatches").forEach(box => {
    box.innerHTML = "";
    SWATCHES.forEach(c => {
      const b = document.createElement("button");
      b.style.background = c; b.title = c;
      b.onclick = () => setPath(box.dataset.target, c);
      box.appendChild(b);
    });
  });
}

function bindChips(id, path) {
  $$(`#${id} button`).forEach(b => b.onclick = () => setPath(path, b.dataset.v));
}
function bindRange(id, path, fmt = v => v) {
  const el = $("#" + id);
  el.oninput = () => { $(`#${id}-v`).textContent = fmt(+el.value); setPath(path, +el.value); };
}
function bindColor(id, path) {
  $("#" + id).oninput = e => setPath(path, e.target.value.toUpperCase());
}

function headerList() {
  const hs = cfg.direct.headers;
  const ids = devHeaders.length ? devHeaders.filter(h => h.present).map(h => h.id) : ["d1", "d2", "d3"];
  return ids.map(id => ({ id, ...hs[id] }));
}

function buildHeaderRows() {
  // hieu ung dong: bat/tat + mau rieng tung cong
  const d = $("#direct-headers"); d.innerHTML = "";
  headerList().forEach(h => {
    const row = document.createElement("div"); row.className = "hdr";
    row.innerHTML = `
      <label class="toggle" style="margin:0"><input type="checkbox" ${h.on !== false ? "checked" : ""}><span></span></label>
      <b>${esc(h.name || h.id)}</b><span class="muted">${h.count} LED</span>
      <span class="muted">Màu riêng (chỉ Màu tĩnh)</span>
      <span style="display:flex;gap:6px;align-items:center">
        <input type="color" value="${h.color || cfg.direct.color}">
        <button class="btn ghost small" ${h.color ? "" : "disabled"}>Bỏ</button></span>`;
    row.querySelector("input[type=checkbox]").onchange = e => setPath(`direct.headers.${h.id}.on`, e.target.checked);
    row.querySelector("input[type=color]").oninput = e => setPath(`direct.headers.${h.id}.color`, e.target.value.toUpperCase());
    row.querySelector("button").onclick = () => { setPath(`direct.headers.${h.id}.color`, ""); buildHeaderRows(); };
    d.appendChild(row);
  });
  // cai dat: ten + so LED
  const c = $("#cfg-headers"); c.innerHTML = "";
  headerList().forEach(h => {
    const row = document.createElement("div"); row.className = "hdr";
    row.style.gridTemplateColumns = "90px 1fr auto";
    row.innerHTML = `<b>${h.id.toUpperCase().replace("D", "D_LED")}</b>
      <span><input type="text" value="${esc(h.name || "")}" placeholder="Tên (vd: Quạt trước)"></span>
      <span style="display:flex;gap:8px;align-items:center"><input type="number" min="1" max="300" value="${h.count}"><span class="muted">LED</span></span>`;
    row.querySelector("input[type=text]").onchange = e => { setPath(`direct.headers.${h.id}.name`, e.target.value.trim() || h.id); buildHeaderRows(); buildPreview(); };
    row.querySelector("input[type=number]").onchange = e => {
      const n = Math.max(1, Math.min(300, parseInt(e.target.value) || 30));
      setPath(`direct.headers.${h.id}.count`, n); buildHeaderRows(); buildPreview();
    };
    c.appendChild(row);
  });
}
function esc(s) { return String(s).replace(/[&<>"]/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c])); }

function renderControls() {
  if (!cfg) return;
  const mode = cfg.mode;
  $$("#mode-seg button").forEach(b => b.classList.toggle("active", b.dataset.mode === mode));
  $$(".mode-panel").forEach(p => p.classList.toggle("active", p.dataset.for === mode));
  $("#brightness").value = cfg.brightness; $("#brightness-v").textContent = cfg.brightness + "%";

  const e = cfg.effect;
  $$("#effect-type button").forEach(b => b.classList.toggle("active", b.dataset.v === e.type));
  $("#effect-color").value = e.color;
  $("#effect-speed").value = e.speed; $("#effect-speed-v").textContent = e.speed;
  $("#effect-speed-row").style.display = e.type === "static" ? "none" : "";

  const d = cfg.direct;
  $$("#direct-anim button").forEach(b => b.classList.toggle("active", b.dataset.v === d.anim));
  $("#direct-color").value = d.color; $("#direct-color2").value = d.color2;
  $("#direct-speed").value = d.speed; $("#direct-speed-v").textContent = d.speed;
  $("#direct-c1-row").style.display = ["rainbow", "spectrum"].includes(d.anim) ? "none" : "";
  $("#direct-c2-row").style.display = d.anim === "gradient" ? "" : "none";
  $("#direct-speed-row").style.display = d.anim === "solid" ? "none" : "";

  const t = cfg.temp;
  $$("#temp-source button").forEach(b => b.classList.toggle("active", b.dataset.v === t.source));
  $("#temp-cold").value = t.cold; $("#temp-hot").value = t.hot;
  if (document.activeElement !== $("#temp-low")) $("#temp-low").value = t.low;
  if (document.activeElement !== $("#temp-high")) $("#temp-high").value = t.high;
  $("#temp-grad").style.background = `linear-gradient(90deg, ${t.cold}, ${t.hot})`;

  $("#opt-tray").checked = cfg.close_to_tray !== false;
  $("#opt-ram").checked = !cfg.ram || cfg.ram.on !== false;
  $("#opt-gpu").checked = !cfg.gpu || cfg.gpu.on !== false;
  $("#led-ram").checked = $("#opt-ram").checked;
  $("#led-gpu").checked = $("#opt-gpu").checked;
  document.documentElement.dataset.theme = cfg.ui_theme === "light" ? "light" : "dark";
  const st = $("#btn-save-board"); st.disabled = mode !== "effect";
  const hints = { effect: "Chip tự chạy", direct: "App vẽ ~20 khung/giây", temp: "Cập nhật 4 lần/giây", off: "" };
  $("#preview-hint").textContent = hints[mode] || "";
}

const EFFECT_NAMES = { static: "Tĩnh", pulse: "Thở", blink: "Nhấp nháy", cycle: "Đổi màu", wave: "Sóng" };
const ANIM_NAMES = { solid: "Màu tĩnh", rainbow: "Cầu vồng", spectrum: "Phổ màu", breathe: "Thở", gradient: "Chuyển 2 màu" };
function modeSummary(gpu = false) {
  const m = cfg.mode;
  if (m === "off") return "Tắt đèn";
  if (m === "temp") return `Theo nhiệt ${({ cpu: "CPU", gpu: "GPU", max: "cao nhất" })[cfg.temp.source] || ""}`;
  if (m === "effect") {
    const t = cfg.effect.type;
    return (gpu && t === "wave" ? "Đổi màu" : EFFECT_NAMES[t] || t) + ` · ${cfg.brightness}%`;
  }
  return (ANIM_NAMES[cfg.direct.anim] || cfg.direct.anim) + ` · ${cfg.brightness}%`;
}

/* ---------------------------------------------------------- xem truoc --- */
function buildPreview() {
  const p = $("#preview"); p.innerHTML = "";
  headerList().forEach(h => {
    const row = document.createElement("div"); row.className = "strip";
    row.innerHTML = `<div class="lbl">${esc(h.name || h.id)}<small>${h.id.replace("d", "D_LED")} · ARGB</small></div><canvas></canvas><div class="cnt">${h.count} LED</div>`;
    row.dataset.id = h.id; row.dataset.n = h.count;
    p.appendChild(row);
  });
  const row = document.createElement("div"); row.className = "strip"; row.dataset.id = "rgb"; row.dataset.n = 1;
  row.innerHTML = `<div class="lbl">12V RGB<small>LED_C · 1 màu</small></div><canvas></canvas><div class="cnt">1 vùng</div>`;
  p.appendChild(row);
  const ram = (state.ram && state.ram.devices) || [];
  ram.forEach((d, i) => {
    const r = document.createElement("div"); r.className = "strip"; r.dataset.id = "ram"; r.dataset.n = d.leds;
    r.innerHTML = `<div class="lbl">RAM ${i + 1}<small>${d.addr} · ${d.leds} LED</small></div><canvas></canvas><div class="cnt">${d.leds} LED</div>`;
    p.appendChild(r);
  });
  const gr = document.createElement("div"); gr.className = "strip"; gr.dataset.id = "gpu"; gr.dataset.n = 1;
  gr.innerHTML = `<div class="lbl">Card<small>RTX 5060 · 0x75</small></div><canvas></canvas><div class="cnt">6 vùng</div>`;
  p.appendChild(gr);
  ramSig = JSON.stringify(ram);
}
let ramSig = "";

const hex2rgb = h => [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16) || 0);
const lerp = (a, b, t) => a.map((v, i) => v + (b[i] - v) * t);
function hsv(h, s = 1, v = 1) {
  const f = n => { const k = (n + h * 6) % 6; return v - v * s * Math.max(0, Math.min(k, 4 - k, 1)); };
  return [f(5) * 255, f(3) * 255, f(1) * 255];
}
function colorsFor(id, n, t) {
  const k = cfg.brightness / 100;
  const sc = c => c.map(v => v * k);
  const m = cfg.mode;
  if (m === "off" || (id === "ram" && cfg.ram && cfg.ram.on === false)) return Array(n).fill([0, 0, 0]);
  if (id === "gpu") {   // card: hieu ung co san (giong engine.gpu_target)
    if (cfg.gpu && cfg.gpu.on === false) return Array(n).fill([0, 0, 0]);
    if (m === "temp") return Array(n).fill(sc(hex2rgb(state.temp_color || cfg.temp.cold)));
    let type, c, sp;
    if (m === "effect") { type = cfg.effect.type; c = hex2rgb(cfg.effect.color); sp = (+cfg.effect.speed + 1) / 5; }
    else {
      const a = cfg.direct.anim; c = hex2rgb(cfg.direct.color); sp = +cfg.direct.speed / 5;
      type = { rainbow: "cycle", spectrum: "cycle", breathe: "pulse" }[a] || "static";
    }
    if (type === "wave" || type === "cycle") return Array(n).fill(sc(hsv((t * sp * 0.08) % 1)));
    if (type === "pulse") return Array(n).fill(sc(c.map(v => v * (0.5 - 0.5 * Math.cos(t * sp * 2)))));
    if (type === "blink") return Array(n).fill(sc((Math.floor(t * sp * 1.5) % 2) ? [0, 0, 0] : c));
    return Array(n).fill(sc(c));
  }
  if (m === "temp") {
    const c = hex2rgb(state.temp_color || cfg.temp.cold);
    return Array(n).fill(sc(c));
  }
  if (m === "effect") {
    const e = cfg.effect, c = hex2rgb(e.color), sp = (+e.speed + 1) / 5;
    if (e.type === "pulse") return Array(n).fill(sc(c.map(v => v * (0.5 - 0.5 * Math.cos(t * sp * 2)))));
    if (e.type === "blink") return Array(n).fill(sc((Math.floor(t * sp * 1.5) % 2) ? [0, 0, 0] : c));
    if (e.type === "cycle") return Array(n).fill(sc(hsv((t * sp * 0.08) % 1)));
    if (e.type === "wave") return Array.from({ length: n }, (_, i) => sc(hsv((i / Math.max(n, 12) + t * sp * 0.15) % 1)));
    return Array(n).fill(sc(c));
  }
  // direct - giong engine.py
  const d = cfg.direct, ph = t * d.speed / 10, c1 = hex2rgb(d.color), c2 = hex2rgb(d.color2);
  const h = d.headers[id];
  if (id === "ram") {   // RAM dung hieu ung co san cua chip ENE (gan dung)
    if (cfg.ram && cfg.ram.on === false) return Array(n).fill([0, 0, 0]);
    if (d.anim === "rainbow") return Array.from({ length: n }, (_, i) => sc(hsv((i / n + ph * 0.5) % 1)));
    if (d.anim === "spectrum") return Array(n).fill(sc(hsv((ph * 0.15) % 1)));
    if (d.anim === "breathe") return Array(n).fill(sc(c1.map(v => v * (0.08 + 0.92 * (0.5 - 0.5 * Math.cos(ph * 2))))));
    return Array(n).fill(sc(c1));
  }
  if (id === "rgb") {
    if (d.anim === "rainbow" || d.anim === "spectrum") return [sc(hsv((ph * 0.15) % 1))];
    if (d.anim === "breathe") return [sc(c1.map(v => v * (0.08 + 0.92 * (0.5 - 0.5 * Math.cos(ph * 2)))))];
    return [sc(hex2rgb(d.rgb12v || d.color))];
  }
  if (h && h.on === false) return Array(n).fill([0, 0, 0]);
  if (h && h.color && d.anim === "solid") return Array(n).fill(sc(hex2rgb(h.color)));
  switch (d.anim) {
    case "rainbow": return Array.from({ length: n }, (_, i) => sc(hsv((i / n + ph * 0.5) % 1)));
    case "spectrum": return Array(n).fill(sc(hsv((ph * 0.15) % 1)));
    case "breathe": return Array(n).fill(sc(c1.map(v => v * (0.08 + 0.92 * (0.5 - 0.5 * Math.cos(ph * 2)))))) ;
    case "gradient": return Array.from({ length: n }, (_, i) => sc(lerp(c1, c2, 0.5 - 0.5 * Math.cos(2 * Math.PI * i / n + ph * 2))));
    default: return Array(n).fill(sc(c1));
  }
}
/* --------------------------------------------- hinh minh hoa (tong quan) --- */
const SVGNS = "http://www.w3.org/2000/svg";
function svgEl(tag, attrs, parent) {
  const e = document.createElementNS(SVGNS, tag);
  for (const k in attrs) e.setAttribute(k, attrs[k]);
  parent.appendChild(e); return e;
}
const art = { ram: [], io: [], bottom: [] };
function buildArt() {
  const rg = $("#ram-g"); rg.innerHTML = ""; art.ram = [];
  [194, 210, 226, 242].forEach(x => {
    svgEl("rect", { x: x - 2, y: 50, width: 15, height: 154, rx: 2, class: "slot" }, rg);
    svgEl("rect", { x, y: 52, width: 11, height: 150, rx: 2, class: "ram-body" }, rg);
    svgEl("rect", { x: x + 1, y: 54, width: 9, height: 146, rx: 1.5, class: "ram-cap" }, rg);
    const cells = [];
    for (let j = 0; j < 8; j++) cells.push(svgEl("rect", { x: x + 3, y: 58 + j * 17.6, width: 5, height: 14, rx: 2, class: "led" }, rg));
    art.ram.push(cells);
  });
  const io = $("#io-leds"); io.innerHTML = ""; art.io = [];
  for (let j = 0; j < 12; j++) art.io.push(svgEl("rect", { x: 50, y: 22 + j * 8.8, width: 4, height: 7, rx: 1.5, class: "led" }, io));
  const bt = $("#bottom-leds"); bt.innerHTML = ""; art.bottom = [];
  for (let j = 0; j < 16; j++) art.bottom.push(svgEl("rect", { x: 24 + j * 10.4, y: 300, width: 8, height: 3, rx: 1.5, class: "led" }, bt));
  const fins = $("#card-fins"); fins.innerHTML = "";
  let d = "";
  for (let x = 34; x < 540; x += 7) d += `M${x} 16V64`;
  svgEl("path", { d }, fins);
}
const rgbs = c => `rgb(${c.map(Math.round).join(",")})`;
function paintCells(cells, cols) {
  cells.forEach((el, i) => {
    const c = cols[Math.floor(i * cols.length / cells.length)] || [0, 0, 0];
    const lit = c[0] + c[1] + c[2] > 12;
    el.setAttribute("fill", lit ? rgbs(c) : "var(--slot)");
    el.style.filter = lit ? `drop-shadow(0 0 3px ${rgbs(c)})` : "";
  });
}
function drawArt(t) {
  const hs = headerList();
  art.ram.forEach(cells => paintCells(cells, colorsFor("ram", 8, t)));
  paintCells(art.io, colorsFor(hs[0] ? hs[0].id : "rgb", 12, t));
  paintCells(art.bottom, colorsFor(hs[1] ? hs[1].id : "rgb", 16, t));
  const g = colorsFor("gpu", 1, t)[0];
  const lit = g[0] + g[1] + g[2] > 12;
  $("#gpu-stripe").setAttribute("fill", lit ? rgbs(g) : "var(--card2)");
  $("#gpu-glow").setAttribute("fill", lit ? rgbs(g) : "transparent");
}

function drawPreview(ts) {
  if (cfg && $("#page-home").classList.contains("active")) drawArt(ts / 1000);
  if (cfg && $("#page-led").classList.contains("active")) {
    const t = ts / 1000;
    $$("#preview .strip").forEach(row => {
      const cv = row.querySelector("canvas"); const n = +row.dataset.n;
      const w = cv.clientWidth, hh = cv.clientHeight, dpr = devicePixelRatio || 1;
      if (cv.width !== w * dpr) { cv.width = w * dpr; cv.height = hh * dpr; }
      const g = cv.getContext("2d"); g.setTransform(dpr, 0, 0, dpr, 0, 0);
      g.clearRect(0, 0, w, hh);
      const cols = colorsFor(row.dataset.id, n, t);
      if (n === 1) {
        const [r, gg, b] = cols[0].map(Math.round);
        const gr = g.createLinearGradient(0, 0, w, 0);
        gr.addColorStop(0, `rgba(${r},${gg},${b},.15)`); gr.addColorStop(.5, `rgb(${r},${gg},${b})`); gr.addColorStop(1, `rgba(${r},${gg},${b},.15)`);
        g.fillStyle = gr; g.fillRect(0, 3, w, hh - 6);
      } else {
        const step = w / n, rad = Math.max(1.5, Math.min(step * 0.38, hh * 0.38));
        cols.forEach((c, i) => {
          const [r, gg, b] = c.map(Math.round), x = step * (i + 0.5);
          g.shadowColor = `rgb(${r},${gg},${b})`; g.shadowBlur = 8;
          g.fillStyle = `rgb(${r},${gg},${b})`;
          g.beginPath(); g.arc(x, hh / 2, rad, 0, Math.PI * 2); g.fill();
        });
        g.shadowBlur = 0;
      }
    });
  }
  requestAnimationFrame(drawPreview);
}

/* ----------------------------------------------------------- cam bien --- */
function fmt(v, d = 0) { return v === undefined || v === null ? "–" : (+v).toFixed(d); }
function spark(cv, arr, max, color) {
  const w = cv.clientWidth, h = cv.clientHeight, dpr = devicePixelRatio || 1;
  if (!w) return;
  cv.width = w * dpr; cv.height = h * dpr;
  const g = cv.getContext("2d"); g.scale(dpr, dpr);
  if (arr.length < 2) return;
  const x = i => i / (60 - 1) * w, y = v => h - 4 - (Math.min(v, max) / max) * (h - 8);
  const off = 60 - arr.length;
  g.beginPath(); arr.forEach((v, i) => i ? g.lineTo(x(i + off), y(v)) : g.moveTo(x(i + off), y(v)));
  g.strokeStyle = color; g.lineWidth = 1.6; g.stroke();
  g.lineTo(x(59), h); g.lineTo(x(off), h); g.closePath();
  const gr = g.createLinearGradient(0, 0, 0, h); gr.addColorStop(0, color + "55"); gr.addColorStop(1, color + "00");
  g.fillStyle = gr; g.fill();
}
function renderState() {
  const s = state.sensors || {};
  const st = $("#status");
  st.className = "status " + (state.connected ? "ok" : "bad");
  st.querySelector("span").textContent = state.connected
    ? `Đã kết nối · ${(state.device && state.device.product) || "IT5711"}`
    : (state.error || "Chưa kết nối");
  $("#m-cpu").textContent = s.cpu_temp != null ? fmt(s.cpu_temp) + "°C" : fmt(s.cpu_load) + "%";
  $("#m-gpu").textContent = fmt(s.gpu_temp) + "°C";
  $("#m-fps").textContent = state.fps ? fmt(state.fps) : "–";

  // tong quan
  $("#h-cpu-temp").textContent = fmt(s.cpu_temp);
  $("#h-cpu-pwr").textContent = fmt(s.cpu_power);
  $("#h-gpu-temp").textContent = fmt(s.gpu_temp);
  $("#h-gpu-pwr").textContent = fmt(s.gpu_power);
  if (s.cpu_name) {
    const cpu = s.cpu_name.replace(/^Intel\(R\) Core\(TM\)\s*/i, "").replace(/\s+/g, " ");
    const gpu = (s.gpu_name || "").replace(/^NVIDIA GeForce\s*/i, "");
    $("#sys-line").textContent = `${cpu} · ${s.ram ? Math.round(s.ram[1]) + " GB DDR4" : "DDR4"} · ${gpu}`;
  }
  if (cfg) {
    const setRow = (key, text, ok, stText) => {
      $(`#r-${key}`).textContent = text;
      const st = $(`#r-${key}-st`); st.textContent = stText; st.className = ok === true ? "" : ok === false ? "err" : "off";
      $(`#r-${key}-dot`).className = "dot" + (ok === true ? " ok" : ok === false ? " err" : "");
    };
    setRow("led", modeSummary(), !!state.connected, state.connected ? "Hoạt động" : "Mất kết nối");
    const ram = state.ram || {}, ramOn = !cfg.ram || cfg.ram.on !== false;
    const nram = (ram.devices || []).length;
    setRow("ram", ramOn ? (nram ? `${nram} thanh ADATA · ${modeSummary()}` : (ram.status || "–")) : "Không đồng bộ",
      ramOn ? (nram ? true : null) : null, ramOn ? (nram ? "Hoạt động" : "Đang dò") : "Tắt");
    const g = state.gpu || {}, gOn = !cfg.gpu || cfg.gpu.on !== false, gErr = /lỗi/i.test(g.status || "");
    setRow("gpu", gOn ? (gErr ? g.status : "6 vùng · " + modeSummary(true)) : "Không đồng bộ",
      gOn ? (gErr ? false : true) : null, gOn ? (gErr ? "Lỗi" : "Hoạt động") : "Tắt");
  }
  $("#r-cpu").textContent = `${fmt(s.cpu_temp)}°C · ${fmt(s.cpu_load)}% · ${fmt(s.cpu_power)} W`;
  $("#r-gpus").textContent = `${fmt(s.gpu_temp)}°C · ${s.gpu_clock || "–"} MHz · ${fmt(s.gpu_power)} W`;

  for (const k in hist) { if (s[k] != null) { hist[k].push(s[k]); if (hist[k].length > 60) hist[k].shift(); } }
  $$(".tile").forEach(tl => {
    const k = tl.dataset.k; tl.querySelector("b").textContent = fmt(s[k]);
    spark(tl.querySelector("canvas"), hist[k], 100, k.includes("temp") ? "#FF6A13" : "#00A2FF");
  });
  $("#cpu-name").textContent = s.cpu_name || "CPU";
  $("#gpu-name").textContent = s.gpu_name || "GPU";
  $("#s-cpu_clock").textContent = s.cpu_clock ? s.cpu_clock + " MHz" : "–";
  $("#s-cpu_power").textContent = s.cpu_power != null ? s.cpu_power + " W" : "–";
  $("#s-ram").textContent = s.ram ? `${s.ram[0]} / ${s.ram[1]} GB (${fmt(s.ram_load)}%)` : "–";
  const src = { lhm: "LibreHardwareMonitor (CPU Package)", acpi: "Vùng nhiệt ACPI (ước lượng)",
    none: state.admin ? "Chưa đọc được" + (state.lhm_err ? " — " + state.lhm_err : "") : "Cần chạy quyền Admin" };
  $("#s-cpu_src").textContent = src[state.cpu_temp_src] || "–";
  $("#s-gpu_clock").textContent = s.gpu_clock ? s.gpu_clock + " MHz" : "–";
  $("#s-gpu_power").textContent = s.gpu_power != null ? s.gpu_power + " W" : "–";
  $("#s-gpu_fan").textContent = s.gpu_fan != null ? s.gpu_fan + "%" : "–";
  $("#s-gpu_mem").textContent = s.gpu_mem ? `${s.gpu_mem[0]} / ${s.gpu_mem[1]} GB` : "–";

  // nhiet do
  if (cfg) {
    const lo = +cfg.temp.low, hi = +cfg.temp.high, v = state.temp_now;
    const pct = v == null ? 0 : Math.max(0, Math.min(1, (v - lo) / Math.max(1, hi - lo)));
    $("#temp-needle").style.left = (pct * 100) + "%";
    $("#temp-now").textContent = v == null ? "–" : fmt(v) + "°C";
    $("#temp-warn").textContent = (cfg.temp.source !== "gpu" && s.cpu_temp == null)
      ? "Chưa đọc được nhiệt CPU" + (state.admin ? "." : " — app cần chạy quyền Admin.") : "";
  }

  $("#gpu-status").textContent = (state.gpu || {}).status || "–";
  // LED RAM
  const ram = state.ram || {};
  $("#ram-status").textContent = ram.status || "–";
  $("#ram-list").innerHTML = (ram.devices || []).map((d, i) =>
    `<dt>RAM ${i + 1}</dt><dd>${esc(d.name)} · ${d.addr} · ${d.leds} LED</dd>`).join("");
  if (JSON.stringify(ram.devices || []) !== ramSig) buildPreview();

  // thong tin chip
  const d = state.device || {};
  if (d.product) {
    $("#dev-info").innerHTML = [
      ["Chip", d.product], ["USB", "048D:" + d.pid], ["Firmware", d.fw], ["Chip ID", d.chip_id],
      ["Cổng ARGB", (d.headers || []).filter(h => h.present).map(h => h.name).join(", ")],
    ].map(([a, b]) => `<dt>${a}</dt><dd>${esc(b || "–")}</dd>`).join("");
    if (JSON.stringify(d.headers) !== JSON.stringify(devHeaders)) {
      devHeaders = d.headers || []; buildHeaderRows(); buildPreview();
    }
  }
}

function showPage(id) {
  $$(".page").forEach(p => p.classList.toggle("active", p.id === "page-" + id));
  const pg = $("#page-" + id);
  $(".app").classList.toggle("sub", id !== "home");
  $("#crumb-title").textContent = pg ? pg.dataset.title : "";
  $("#center-tag").style.display = id === "home" ? "" : "none";
  renderState();
}

/* ---------------------------------------------------------------- init --- */
async function init() {
  buildSwatches(); buildArt();
  $$("[data-page]").forEach(b => b.onclick = () => showPage(b.dataset.page));
  $("#btn-theme").onclick = () => setPath("ui_theme", cfg && cfg.ui_theme === "light" ? "dark" : "light");
  $("#btn-rescan").onclick = () => { api().reconnect(); toast("Đang quét lại kết nối…"); };
  $("#led-ram").onchange = e => setPath("ram.on", e.target.checked);
  $("#led-gpu").onchange = e => setPath("gpu.on", e.target.checked);
  $$("#mode-seg button").forEach(b => b.onclick = () => patch({ mode: b.dataset.mode }, true));
  bindRange("brightness", "brightness", v => v + "%");
  bindChips("effect-type", "effect.type"); bindColor("effect-color", "effect.color"); bindRange("effect-speed", "effect.speed");
  bindChips("direct-anim", "direct.anim"); bindColor("direct-color", "direct.color"); bindColor("direct-color2", "direct.color2");
  bindRange("direct-speed", "direct.speed");
  bindChips("temp-source", "temp.source"); bindColor("temp-cold", "temp.cold"); bindColor("temp-hot", "temp.hot");
  $("#temp-low").onchange = e => setPath("temp.low", Math.min(+e.target.value, cfg.temp.high - 1));
  $("#temp-high").onchange = e => setPath("temp.high", Math.max(+e.target.value, cfg.temp.low + 1));
  $("#opt-tray").onchange = e => setPath("close_to_tray", e.target.checked);
  $("#opt-ram").onchange = e => setPath("ram.on", e.target.checked);
  $("#opt-gpu").onchange = e => setPath("gpu.on", e.target.checked);

  await whenReady();
  const b = await api().bootstrap();
  cfg = b.cfg; state = b.state;
  devHeaders = (state.device && state.device.headers) || [];
  $("#opt-autostart").checked = !!b.autostart;
  $("#opt-autostart").onchange = async e => {
    const r = await api().set_autostart(e.target.checked);
    e.target.checked = r.on;
    toast(r.ok ? (r.on ? "Đã bật khởi động cùng Windows" : "Đã tắt khởi động cùng Windows") : r.error, !r.ok);
  };
  $("#btn-save-board").onclick = async () => {
    await flush();
    const r = await api().save_to_board();
    toast(r.ok ? "Đã lưu hiệu ứng vào bo mạch" : r.error, !r.ok);
  };
  $("#btn-reconnect").onclick = () => { api().reconnect(); toast("Đang kết nối lại…"); };
  $("#btn-min").onclick = () => api().minimize();
  $("#btn-close").onclick = () => cfg.close_to_tray !== false ? api().hide() : api().quit();
  $("#btn-quit").onclick = () => api().quit();

  buildHeaderRows(); buildPreview(); renderControls(); renderState();
  requestAnimationFrame(drawPreview);
  setInterval(async () => {
    try { state = await api().poll(); renderState(); } catch (e) { /* bo qua */ }
  }, 1000);
}
init();
