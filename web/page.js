// What somebody chooses in the window counts for the page at once, and is kept for the next visit.
const root = document.documentElement;
const bar = document.querySelector(".bar");
const keep = (name, value) => { try { localStorage.setItem("plumora-" + name, value); } catch { /* It is chosen for this visit. */ } };

for (const name of ["look", "accent", "edge"]) {
  for (const input of document.querySelectorAll(`input[name="${name}"]`)) {
    input.checked = input.value === root.dataset[name];
    input.addEventListener("change", () => {
      root.dataset[name] = input.value;
      keep(name, input.value);
      if (name === "edge") {
        bar.classList.remove("again");
        void bar.offsetWidth;
        bar.classList.add("again");
      }
    });
  }
}

const time = document.querySelector(".bar time");
function tick() {
  const now = new Date();
  const thai = root.lang === "th";
  time.dateTime = now.toISOString();
  time.children[0].textContent = now.toLocaleTimeString(thai ? "th-TH" : "en-US", { hour: "numeric", minute: "2-digit" });
  time.children[1].textContent = now.toLocaleDateString(thai ? "th-TH" : "en-GB", { day: "numeric", month: "long", year: "numeric" });
}
tick();
setInterval(tick, 5000);

document.getElementById("language").addEventListener("click", () => {
  root.lang = root.lang === "th" ? "en" : "th";
  keep("lang", root.lang);
  tick();
});

// The part of the page that somebody reads is marked on the bar.
const links = new Map([...document.querySelectorAll('.bar a[href^="#"]')].map((link) => [link.hash.slice(1), link]));
const seen = new IntersectionObserver((all) => {
  for (const { target, isIntersecting } of all) {
    if (isIntersecting) for (const [id, link] of links) id === target.id ? link.setAttribute("aria-current", "true") : link.removeAttribute("aria-current");
  }
}, { rootMargin: "-45% 0px -45% 0px" });
for (const id of links.keys()) seen.observe(document.getElementById(id));
