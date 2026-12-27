// The desktop at the top of the page. Nothing is sent anywhere.
const root = document.documentElement;
const kept = (name) => { try { return localStorage.getItem("plumora-" + name); } catch { return null; } };
const keep = (name, value) => { try { localStorage.setItem("plumora-" + name, value); } catch { /* only for this visit then */ } };
const find = (what, where = document) => where.querySelector(what);
const all = (what, where = document) => [...where.querySelectorAll(what)];

// Windows. They are placed by the same rules as in the desktop itself (see labwc/labwc.patch).
const room = find(".room"), windows = all(".window");
const GAP = 14;
let way = "none", active = windows[0], first = 0;
const free = new Map(windows.map((one) => [one, one.dataset.free.split(" ").map((part) => part / 100)]));

function cut(rest, wide, part) {
  const taken = { ...rest };
  if (wide) {
    taken.w = Math.round((rest.w - GAP) * part);
    rest.x += taken.w + GAP; rest.w -= taken.w + GAP;
  } else {
    taken.h = Math.round((rest.h - GAP) * part);
    rest.y += taken.h + GAP; rest.h -= taken.h + GAP;
  }
  return taken;
}
function put(one, box, waits = false) {
  for (const side of "xywh") one.style.setProperty("--" + side, box[side] + "px");
  one.classList.toggle("waits", waits);
}
function arrange() {
  const whole = { x: 0, y: 0, w: room.clientWidth, h: room.clientHeight }, rest = { ...whole };
  const last = windows.length - 1;
  room.classList.toggle("free", way === "none");
  if (way === "none") {
    for (const [one, [x, y, w, h]] of free) {
      const box = { w: Math.min(whole.w, Math.max(300, w * whole.w)), h: Math.min(whole.h, Math.max(250, h * whole.h)) };
      put(one, { ...box, x: Math.min(x * whole.w, whole.w - box.w), y: Math.min(y * whole.h, whole.h - box.h) });
    }
  } else if (way === "row" || way === "one") {
    // The row moves no more than it has to, until the window with the focus is seen.
    const seats = way === "one" || whole.w < 1100 ? 1 : whole.w < 2400 ? 2 : 3;
    const at = windows.indexOf(active);
    first = Math.min(Math.max(first, at - seats + 1), at, windows.length - seats);
    const width = (whole.w - GAP * (seats - 1)) / seats;
    windows.forEach((one, index) => {
      const place = Math.min(Math.max(index - first, 0), seats - 1);
      put(one, { ...whole, x: place * (width + GAP), w: width }, index < first || index >= first + seats);
    });
  } else {
    const wide = whole.w > whole.h;
    windows.forEach((one, index) => {
      if (index === last) put(one, rest);
      else if (index === 0) put(one, cut(rest, wide, .5));
      else if (way === "main") put(one, cut(rest, !wide, 1 / (windows.length - index)));
      else put(one, cut(rest, rest.w > rest.h, .5));
    });
  }
}
function focus(one) {
  active = one;
  for (const other of windows) {
    other.classList.toggle("active", other === one);
    other.style.zIndex = other === one ? 2 : 1;
    const button = find(`[data-window="${other.id}"]`);
    if (other === one) button.setAttribute("aria-current", "true"); else button.removeAttribute("aria-current");
  }
  arrange();
}
function choose(next) {
  way = next;
  find(`[name=way][value=${next}]`).checked = true;
  arrange();
}
for (const one of windows) {
  one.addEventListener("pointerdown", () => { if (active !== one) focus(one); });
  one.addEventListener("focusin", () => { if (active !== one) focus(one); });
  const title = find(".title", one);
  title.addEventListener("pointerdown", (event) => {
    if (way !== "none") return;
    title.setPointerCapture(event.pointerId);
    one.classList.add("held");
    const from = [event.clientX - one.offsetLeft, event.clientY - one.offsetTop];
    const move = (now) => {
      const place = free.get(one);
      place[0] = Math.min(Math.max(now.clientX - from[0], 0), room.clientWidth - one.offsetWidth) / room.clientWidth;
      place[1] = Math.min(Math.max(now.clientY - from[1], 0), room.clientHeight - one.offsetHeight) / room.clientHeight;
      arrange();
    };
    title.addEventListener("pointermove", move);
    title.addEventListener("lostpointercapture", () => {
      title.removeEventListener("pointermove", move);
      one.classList.remove("held");
    }, { once: true });
  });
}
for (const button of all("[data-window]")) button.addEventListener("click", () => focus(document.getElementById(button.dataset.window)));
for (const choice of all("[name=way]")) choice.addEventListener("change", () => choose(choice.value));
new ResizeObserver(arrange).observe(room);
focus(active);
// A small screen shows one window, as the desktop does. On a large one they begin where somebody left them, and then arrange themselves.
const small = innerWidth < 860;
if (small || matchMedia("(prefers-reduced-motion: reduce)").matches) choose(small ? "one" : "halves");
else {
  const begin = setTimeout(() => choose("halves"), 1100);
  room.addEventListener("pointerdown", () => clearTimeout(begin), { once: true });
}

// The sky of the hour, with the colors of the desktop (see crates/undora-desktop/src/shell/sky.rs).
const NIGHT = [["b9c3ee", "cfc8f3", "dccdee"], ["4a5a96", "655fa3", "82709f"]];
const DAY = [["cfdcfb", "e9e2fa", "f7e4ec"], ["6f86c4", "8f86c9", "b18fc0"]];
const SKIES = [
  [0, NIGHT], [300, NIGHT], [390, [["c9d6fa", "f3dcec", "ffd9c7"], ["6f86c4", "a58ac2", "d39a9e"]]], [540, DAY], [960, DAY],
  [1095, [["c4c6f5", "f4cfe0", "ffc9a8"], ["5f6fb5", "a07cb8", "d68c86"]]], [1230, NIGHT], [1440, NIGHT],
];
let minute = null;
const now = () => { const time = new Date(); return time.getHours() * 60 + time.getMinutes(); };
function sky() {
  const shown = minute ?? Math.floor(now() / 15) * 15, look = root.dataset.look === "dark" ? 1 : 0;
  const next = SKIES.findIndex(([from]) => from > shown), [from, old] = SKIES[next - 1], [to, fresh] = SKIES[next];
  const part = Math.round((shown - from) / (to - from) * 100);
  [1, 2, 3].forEach((place) => root.style.setProperty("--sky-" + place,
    `color-mix(in srgb, #${fresh[look][place - 1]} ${part}%, #${old[look][place - 1]})`));
  find("#hour").value = shown;
  find("#hour-now").textContent = String(Math.floor(shown / 60)).padStart(2, "0") + ":" + String(shown % 60).padStart(2, "0");
}
find("#hour").addEventListener("input", (event) => { minute = Number(event.target.value); sky(); });

function look(name) {
  root.dataset.look = name;
  find("#look").setAttribute("aria-pressed", name === "dark");
  sky();
}
find("#look").addEventListener("click", () => {
  look(root.dataset.look === "dark" ? "light" : "dark");
  keep("look", root.dataset.look);
});

const ACCENTS = { "#6a57d5": "Violet / ม่วง", "#2f6fe0": "Blue / น้ำเงิน", "#0a7f83": "Teal / เขียวน้ำทะเล", "#2c8547": "Green / เขียว", "#c2560c": "Orange / ส้ม", "#c83a74": "Pink / ชมพู", "#5c6170": "Gray / เทา" };
function accent(color) {
  root.style.setProperty("--accent", color);
  for (const button of all("#accents button")) button.setAttribute("aria-pressed", button.dataset.color === color);
}
for (const [color, name] of Object.entries(ACCENTS)) {
  const button = document.createElement("button");
  button.type = "button"; button.dataset.color = color; button.title = name;
  button.setAttribute("aria-label", name);
  button.style.setProperty("--c", color);
  button.addEventListener("click", () => { accent(color); keep("accent", color); });
  find("#accents").append(button);
}
accent(kept("accent") in ACCENTS ? kept("accent") : "#6a57d5");
look(root.dataset.look);

// The clock, and the language.
const clock = find(".bar time");
function tell() {
  const time = new Date(), local = root.lang === "th" ? "th-TH-u-ca-buddhist" : "en-GB";
  clock.dateTime = time.toISOString();
  find("b", clock).textContent = time.toLocaleTimeString(local, { hour: "2-digit", minute: "2-digit" });
  find("span", clock).textContent = root.lang === "th"
    ? time.toLocaleDateString(local, { weekday: "long", day: "numeric", month: "long" }) + " " + (time.getFullYear() + 543)
    : time.toLocaleDateString(local, { weekday: "long", day: "numeric", month: "long", year: "numeric" });
  if (minute === null) sky();
}
function speak(language) {
  root.lang = language;
  document.title = language === "th" ? "Plumora: เดสก์ท็อป Linux ที่ใช้แล้วสบายตา" : "Plumora: a calm desktop for Linux";
  tell();
}
find("#language").addEventListener("click", () => {
  speak(root.lang === "th" ? "en" : "th");
  keep("language", root.lang);
});
speak(root.lang);
setInterval(tell, 10000);

// The same keys on the American and the Thai Kedmanee layout.
const american = "`1234567890-=qwertyuiop[]\\asdfghjkl;'zxcvbnm,./~!@#$%^&*()_+QWERTYUIOP{}|ASDFGHJKL:\"ZXCVBNM<>?";
const thai = "_ๅ/-ภถุึคตจขชๆไำพะัีรนยบลฃฟหกดเ้่าสวงผปแอิืทมใฝ%+๑๒๓๔ู฿๕๖๗๘๙๐\"ฎฑธํ๊ณฯญฐ,ฅฤฆฏโฌ็๋ษศซ.()ฉฮฺ์?ฒฬฦ";
const field = find("#wrong");
function repair() {
  const [from, to] = /[\u0e00-\u0e7f]/.test(field.value) ? [thai, american] : [american, thai];
  field.value = Array.from(field.value, (letter) => to[from.indexOf(letter)] ?? letter).join("");
}
find("#repair").addEventListener("click", repair);
field.addEventListener("keydown", (event) => { if (event.key === "Enter") repair(); });

// Two screens, each with workspaces of its own.
for (const part of all(".space i")) {
  const [left, top, right, below] = part.style.getPropertyValue("--b").trim().split(/\s+/).map(Number);
  for (const [side, value] of Object.entries({ l: left, t: top, r: 100 - right, u: 100 - below })) part.style.setProperty("--" + side, value + "%");
}
for (const screen of all(".screen")) {
  const show = (number) => {
    for (const space of all(".space", screen)) space.classList.toggle("shown", space.dataset.of === number);
    for (const button of all(".numbers button", screen)) button.setAttribute("aria-pressed", button.textContent === number);
  };
  for (const number of ["1", "2", "3"]) {
    const button = document.createElement("button");
    button.type = "button"; button.textContent = number;
    button.addEventListener("click", () => show(number));
    find(".numbers", screen).append(button);
  }
  show(screen.dataset.space);
}
find("#stage").addEventListener("click", (event) => {
  const on = find("#other").classList.toggle("staged");
  event.currentTarget.setAttribute("aria-pressed", on);
});
