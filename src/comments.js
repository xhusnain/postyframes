const LOOK = `
  body.talk { display: grid; grid-template-columns: minmax(0, 1fr) 340px; place-items: stretch; height: 100dvh; background: #f6f6f4; color: #1b1b1a; font: 14px/20px system-ui, -apple-system, "Segoe UI", sans-serif; }
  .talk .seat { display: grid; place-items: center; min-width: 0; padding: 24px; }
  .talk .stage { position: relative; width: min(100%, calc((100dvh - 48px) * var(--wide))); aspect-ratio: var(--wide); }
  .talk .stage > :first-child { width: 100% !important; max-height: none !important; }
  .talk .pins { position: absolute; inset: 0; pointer-events: none; border-radius: 14px; }
  .talk .pins.asks { pointer-events: auto; cursor: crosshair; box-shadow: inset 0 0 0 2px #1f6feb; }
  .talk .pin { position: absolute; display: grid; place-items: center; width: 24px; height: 24px; margin: -12px 0 0 -12px; border-radius: 50%; background: #1f6feb; color: #fff; font-size: 12px; font-weight: 600; font-variant-numeric: tabular-nums; box-shadow: 0 0 0 2px #fff, 0 2px 8px rgba(0, 0, 0, 0.35); }
  .talk aside { display: flex; flex-direction: column; min-height: 0; background: #fff; border-left: 1px solid #e4e4e0; }
  .talk h1 { margin: 0; padding: 16px 16px 12px; font-size: 17px; line-height: 24px; font-weight: 600; overflow-wrap: anywhere; }
  .talk ol { flex: 1; min-height: 0; margin: 0; padding: 0; overflow-y: auto; list-style: none; }
  .talk li { display: grid; grid-template-columns: 1fr auto; border-top: 1px solid #eeeeea; }
  .talk li > button:first-child { padding: 12px 0 12px 16px; text-align: left; }
  .talk li.on { background: #eef4fd; }
  .talk .who { display: block; color: #63635e; font-size: 12px; line-height: 16px; overflow-wrap: anywhere; }
  .talk .said { display: block; margin-top: 4px; white-space: pre-wrap; overflow-wrap: anywhere; }
  .talk p { margin: 0; color: #63635e; }
  .talk .none { padding: 0 16px 16px; }
  .talk form, .talk .send { display: grid; gap: 8px; padding: 16px; border-top: 1px solid #e4e4e0; }
  .talk label { display: grid; gap: 4px; font-size: 12px; line-height: 16px; color: #63635e; }
  .talk aside :is(input, textarea) { all: unset; box-sizing: border-box; width: 100%; padding: 8px 10px; border: 1px solid #c9c9c4; border-radius: 8px; background: #fff; color: #1b1b1a; font: inherit; font-size: 16px; line-height: 20px; white-space: pre-wrap; overflow-wrap: anywhere; }
  .talk aside textarea { min-height: 76px; max-height: 200px; overflow-y: auto; }
  .talk aside button { all: unset; box-sizing: border-box; cursor: pointer; }
  .talk aside .go, .talk aside .soft { min-height: 36px; padding: 8px 14px; border-radius: 8px; font-weight: 600; text-align: center; }
  .talk aside .go { background: #1b1b1a; color: #fff; }
  .talk aside .go:hover { background: #3a3a38; }
  .talk aside .soft { border: 1px solid #c9c9c4; }
  .talk aside .soft:hover, .talk .off:hover { background: #f1f1ee; }
  .talk aside .off { align-self: start; margin: 8px 8px 0 4px; width: 28px; height: 28px; border-radius: 8px; text-align: center; line-height: 28px; color: #63635e; }
  .talk aside :is(input, textarea, button):focus-visible { outline: 2px solid #1f6feb; outline-offset: 1px; }
  .talk .two { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; }
  .talk [hidden] { display: none !important; }
  @media (max-width: 820px) {
    body.talk { display: block; height: auto; }
    .talk .seat { position: sticky; top: 0; z-index: 1; padding: 0; background: #f6f6f4; }
    .talk .stage { width: min(100%, calc(56dvh * var(--wide))); }
    .talk aside { border-left: 0; }
    .talk ol { overflow: visible; }
    .talk aside .go, .talk aside .soft { min-height: 44px; padding: 12px 14px; }
    .talk aside .off { width: 44px; height: 44px; line-height: 44px; margin-right: 0; }
  }
`;

const MOST = 200, LONG = 1000, NAME = 60;

export const clean = (all) => (Array.isArray(all) ? all : []).slice(0, MOST).flatMap((n) => {
  if (!n || typeof n.text !== "string" || !n.text.trim() || !Number.isFinite(n.at) || n.at < 0) return [];
  const on = Number.isFinite(n.x) && Number.isFinite(n.y);
  return [{ at: Math.round(n.at * 1000) / 1000, ...(on ? { x: Math.round(n.x), y: Math.round(n.y) } : {}), by: typeof n.by === "string" ? n.by.trim().slice(0, NAME) : "", text: n.text.trim().slice(0, LONG) }];
});

const same = (n) => JSON.stringify([n.at, n.by, n.text]);

export const merged = (...lists) => {
  const all = new Map(lists.flat().map((n) => [same(n), n]));
  return [...all.values()].sort((a, b) => a.at - b.at).slice(0, MOST);
};

export const packed = (notes, { film = "", size = [0, 0] } = {}) => {
  const bytes = new TextEncoder().encode(JSON.stringify({ postyframes: "comments", film, size, notes }));
  let text = "";
  for (const b of bytes) text += String.fromCharCode(b);
  return btoa(text).replaceAll("+", "-").replaceAll("/", "_").replace(/=+$/, "");
};

export const opened = (text) => {
  try {
    const raw = atob(text.replaceAll("-", "+").replaceAll("_", "/"));
    const all = JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(Uint8Array.from(raw, (c) => c.charCodeAt(0))));
    return all.postyframes === "comments" ? clean(all.notes) : [];
  } catch { return []; }
};

const clock = (t) => `${Math.floor(t / 60)}:${(Math.floor((t % 60) * 10) / 10).toFixed(1).padStart(4, "0")}`;

const made = (tag, how = {}, ...inside) => {
  const e = Object.assign(document.createElement(tag), how);
  e.append(...inside);
  return e;
};

export function talk({ film = "", size, title }) {
  const player = document.querySelector("postyframes-film, video"), shown = player.closest(".pf") || player, [w, h] = size;
  const key = "postyframes comments " + location.pathname, who = "postyframes name";
  const kept = (k) => { try { return localStorage.getItem(k) || ""; } catch { return ""; } };
  const keep = (k, v) => { try { localStorage.setItem(k, v); } catch {} };
  const given = () => opened(new URLSearchParams(location.hash.slice(1)).get("c") || "");
  const own = () => { try { return clean(JSON.parse(kept(key))); } catch { return []; } };
  let notes = merged(own(), given()), chosen = null, draft = null;

  const pins = made("div", { className: "pins" }), stage = made("div", { className: "stage" }), seat = made("div", { className: "seat" }, stage);
  stage.style.setProperty("--wide", w / h);
  const list = made("ol"), none = made("p", { className: "none", textContent: "No comments yet. Stop the film where something should change and say what." });
  const words = made("textarea", { maxLength: LONG, required: true }), name = made("input", { maxLength: NAME, autocomplete: "name", value: kept(who) });
  const hint = made("p"), moment = made("span");
  const form = made("form", { hidden: true }, made("label", {}, moment, words), hint, made("label", {}, "Your name", name), made("div", { className: "two" }, made("button", { type: "button", className: "soft", textContent: "Cancel", onclick: () => { draft = null; paint(); } }), made("button", { type: "submit", className: "go", textContent: "Add comment" })));
  const start = made("button", { type: "button", className: "go" }), copy = made("button", { type: "button", className: "soft", textContent: "Copy link" }), file = made("button", { type: "button", className: "soft", textContent: "Save as file" });
  const told = made("p", { role: "status" });
  const send = made("div", { className: "send" }, start, made("div", { className: "two" }, copy, file), told);
  const side = made("aside", {}, made("h1", { textContent: title }), none, list, form, send);
  document.head.append(made("style", { textContent: LOOK }));
  document.body.classList.add("talk");
  shown.replaceWith(seat);
  stage.append(shown, pins);
  seat.after(side);

  const pin = (n, label) => {
    const e = made("span", { className: "pin", textContent: label });
    e.style.left = (n.x / w) * 100 + "%";
    e.style.top = (n.y / h) * 100 + "%";
    return e;
  };
  const seen = () => {
    const t = player.currentTime || 0;
    pins.replaceChildren(...(draft ? ("x" in draft ? [pin(draft, notes.length + 1)] : []) : notes.flatMap((n, i) => ("x" in n && (n === chosen ? Math.abs(n.at - t) < 1.5 : Math.abs(n.at - t) < 0.6) ? [pin(n, i + 1)] : []))));
    start.textContent = `Comment at ${clock(t)}`;
  };
  const go = (n) => {
    chosen = n;
    player.pause();
    player.currentTime = n.at;
    paint();
  };
  const paint = () => {
    list.replaceChildren(...notes.map((n, i) => made("li", { className: n === chosen ? "on" : "" },
      made("button", { type: "button", onclick: () => go(n) }, made("span", { className: "who", textContent: [`${i + 1}`, clock(n.at), n.by].filter(Boolean).join(" · ") }), made("span", { className: "said", textContent: n.text, dir: "auto" })),
      made("button", { type: "button", className: "off", textContent: "×", ariaLabel: `Remove comment ${i + 1}`, onclick: () => { notes = notes.filter((x) => x !== n); if (location.hash) history.replaceState(null, "", location.pathname + location.search); save(); } }))));
    none.hidden = notes.length > 0 || !!draft;
    form.hidden = !draft;
    send.hidden = !!draft;
    copy.hidden = file.hidden = !notes.length;
    pins.classList.toggle("asks", !!draft);
    if (draft) {
      moment.textContent = `What should change at ${clock(draft.at)}?`;
      hint.textContent = "x" in draft ? "Click again to move the point." : "Click the picture to point at something.";
    }
    seen();
  };
  const save = () => {
    keep(key, JSON.stringify(notes));
    told.textContent = notes.length ? "Your comments are only in this browser until you send the link or the file." : "";
    paint();
  };
  const link = () => `${location.href.split("#")[0]}#c=${packed(notes, { film, size })}`;

  start.onclick = () => {
    player.pause();
    draft = { at: player.currentTime || 0 };
    chosen = null;
    words.value = "";
    paint();
    words.focus({ preventScroll: true });
  };
  pins.onclick = (e) => {
    const r = pins.getBoundingClientRect();
    Object.assign(draft, { x: ((e.clientX - r.left) / r.width) * w, y: ((e.clientY - r.top) / r.height) * h });
    paint();
    words.focus({ preventScroll: true });
  };
  form.onsubmit = (e) => {
    e.preventDefault();
    const [n] = clean([{ ...draft, by: name.value, text: words.value }]);
    if (!n) return;
    keep(who, name.value.trim());
    draft = null;
    notes = merged(notes, [n]);
    chosen = notes.find((x) => same(x) === same(n));
    save();
  };
  copy.onclick = async () => {
    const text = link();
    try {
      await navigator.clipboard.writeText(text);
      told.textContent = text.length > 6000 ? "Copied, but this link is long and some apps cut long links. The file is safer." : "Copied. Send it back to whoever shared this film with you.";
    } catch {
      history.replaceState(null, "", text);
      told.textContent = "The link in the address bar now holds the comments. Copy it from there.";
    }
  };
  file.onclick = () => {
    const a = made("a", { href: URL.createObjectURL(new Blob([JSON.stringify({ postyframes: "comments", film, size, notes }, null, 2)], { type: "application/json" })), download: `${title || "film"}-comments.json` });
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 60000);
    told.textContent = "Saved. Send the file back to whoever shared this film with you.";
  };
  words.onkeydown = (e) => { if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) form.requestSubmit(); if (e.key === "Escape") { draft = null; paint(); } };
  side.addEventListener("keydown", (e) => e.stopPropagation());
  for (const e of ["timeupdate", "seeked", "pause"]) player.addEventListener(e, seen);
  addEventListener("hashchange", () => { notes = merged(notes, given()); save(); });
  paint();
}
