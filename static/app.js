// Watari client-side behavior. Non-crypto UI glue uses HTMX; password
// encryption (watari.md §9) is native fetch() because htmx's
// `htmx:configRequest` event isn't awaitable and WebCrypto is async.

const RPEN_MAGIC = new Uint8Array([0x52, 0x50, 0x45, 0x4e]);
const RPEN_VERSION = 1;
// PBKDF2 iterations per envelope version. Never change an existing entry: that
// makes everything already encrypted with it undecryptable. To raise the count,
// add a version and bump RPEN_VERSION.
const PBKDF2_ITERATIONS = { 1: 310000 };

// --- Theme toggle (persisted in localStorage; falls back to OS preference) ---
const THEME_KEY = "watari-theme";

function systemTheme() {
  return window.matchMedia?.("(prefers-color-scheme: dark)").matches ? "dark" : "light";
}

function applyTheme(theme) {
  document.documentElement.dataset.theme = theme;
}

applyTheme(localStorage.getItem(THEME_KEY) || systemTheme());

document.getElementById("theme-toggle")?.addEventListener("click", () => {
  const next = document.documentElement.dataset.theme === "dark" ? "light" : "dark";
  localStorage.setItem(THEME_KEY, next);
  applyTheme(next);
});

function csrfToken() {
  return document.querySelector('meta[name="csrf-token"]')?.content ?? "";
}

function formatBytes(bytes) {
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let value = bytes / 1024;
  let i = 0;
  while (value >= 1024 && i < units.length - 1) {
    value /= 1024;
    i += 1;
  }
  return `${value.toFixed(1)} ${units[i]}`;
}

async function deriveKey(password, salt, version, usages) {
  const keyMaterial = await crypto.subtle.importKey(
    "raw",
    new TextEncoder().encode(password),
    "PBKDF2",
    false,
    ["deriveKey"],
  );
  return crypto.subtle.deriveKey(
    { name: "PBKDF2", salt, iterations: PBKDF2_ITERATIONS[version], hash: "SHA-256" },
    keyMaterial,
    { name: "AES-GCM", length: 256 },
    false,
    usages,
  );
}

// Envelope: magic(4) | version(1) | salt(16) | iv(12) | ciphertext+tag
async function encryptEnvelope(password, plaintext) {
  const salt = crypto.getRandomValues(new Uint8Array(16));
  const iv = crypto.getRandomValues(new Uint8Array(12));
  const key = await deriveKey(password, salt, RPEN_VERSION, ["encrypt"]);
  const ciphertext = new Uint8Array(await crypto.subtle.encrypt({ name: "AES-GCM", iv }, key, plaintext));

  const envelope = new Uint8Array(RPEN_MAGIC.length + 1 + salt.length + iv.length + ciphertext.length);
  let offset = 0;
  envelope.set(RPEN_MAGIC, offset); offset += RPEN_MAGIC.length;
  envelope[offset] = RPEN_VERSION; offset += 1;
  envelope.set(salt, offset); offset += salt.length;
  envelope.set(iv, offset); offset += iv.length;
  envelope.set(ciphertext, offset);
  return envelope;
}

async function decryptEnvelope(password, envelope) {
  if (envelope.length < 33 || !RPEN_MAGIC.every((b, i) => envelope[i] === b)) {
    throw new Error("not a Watari encrypted payload");
  }
  const version = envelope[4];
  if (!(version in PBKDF2_ITERATIONS)) {
    throw new Error(`unsupported envelope version ${version}`);
  }
  const salt = envelope.slice(5, 21);
  const iv = envelope.slice(21, 33);
  const ciphertext = envelope.slice(33);
  const key = await deriveKey(password, salt, version, ["decrypt"]);
  const plaintext = await crypto.subtle.decrypt({ name: "AES-GCM", iv }, key, ciphertext);
  return new Uint8Array(plaintext);
}

// --- Highlight the active sidebar link ---
document.querySelectorAll(".sidebar-nav a").forEach((a) => {
  if (new URL(a.href).pathname === location.pathname) a.classList.add("active");
});

// --- Copy-to-clipboard (dashboard rows + post-upload flash) ---
document.addEventListener("click", (e) => {
  const btn = e.target.closest(".copy-btn");
  if (!btn) return;
  const text = btn.dataset.copy;
  if (text) navigator.clipboard?.writeText(text);
});

// --- Human-friendly timestamps (dashboard "Created" column) ---
// The server renders <time class="rel-time" datetime="<RFC 3339, UTC>">; the
// text is rewritten here because "today" and HH:mm depend on the viewer's
// timezone, which the server doesn't know. Full local date/time goes in the
// tooltip.
const relTimeFormat = new Intl.RelativeTimeFormat(document.documentElement.lang || "en", {
  numeric: "always",
});

// [unit, seconds per unit, used while the age in seconds is below this]
const RELATIVE_STEPS = [
  ["minute", 60, 3600],
  ["hour", 3600, 86400],
  ["day", 86400, 7 * 86400],
  ["week", 7 * 86400, 30 * 86400],
  ["month", 30 * 86400, 365 * 86400],
  ["year", 365 * 86400, Infinity],
];

function humanTime(date, now = new Date()) {
  if (date.toDateString() === now.toDateString()) {
    const pad = (n) => String(n).padStart(2, "0");
    return `${pad(date.getHours())}:${pad(date.getMinutes())}`;
  }
  const seconds = Math.max(0, (now - date) / 1000);
  for (const [unit, size, limit] of RELATIVE_STEPS) {
    if (seconds < limit) return relTimeFormat.format(-Math.max(1, Math.floor(seconds / size)), unit);
  }
}

function formatTimes(root) {
  root.querySelectorAll?.("time.rel-time").forEach((el) => {
    const date = new Date(el.getAttribute("datetime"));
    if (Number.isNaN(date.getTime())) return;
    el.textContent = humanTime(date);
    el.title = date.toLocaleString();
  });
}

formatTimes(document);
// Rows added later by "Load more".
document.addEventListener("htmx:load", (e) => formatTimes(e.detail.elt));
// Keep "N minutes ago" from going stale while the page stays open.
setInterval(() => formatTimes(document), 60_000);

// --- Inline HTMX error messages (Delete buttons, upload/paste/shorten forms) ---
// HTMX core drops 4xx/5xx responses without swapping. An element with
// `data-error-target="<selector>"` gets its error body (a flash fragment)
// swapped into that element instead, and the element is cleared again on the
// next successful request. Stands in for htmx's `hx-target-error`, which needs
// the response-targets extension.
function errorTargetFor(detail) {
  const selector = detail.requestConfig?.elt?.dataset?.errorTarget;
  return selector ? document.querySelector(selector) : null;
}

document.addEventListener("htmx:beforeSwap", (e) => {
  const target = errorTargetFor(e.detail);
  if (!target) return;
  if (!e.detail.isError) {
    target.replaceChildren();
    return;
  }
  e.detail.shouldSwap = true;
  e.detail.target = target;
  e.detail.swapOverride = "innerHTML";
});

document.addEventListener("htmx:sendError", (e) => {
  const target = errorTargetFor(e.detail);
  if (target) renderFlash(target, false, "Request failed: could not reach Watari. Reload the page and try again.");
});

// --- Drag-and-drop file input (upload page) ---
function updateDropzoneFile(dropzone) {
  const input = dropzone.querySelector('input[type="file"]');
  const label = dropzone.querySelector(".dropzone-file");
  const file = input?.files?.[0];
  if (!label) return;
  if (file) {
    label.textContent = `${file.name} (${formatBytes(file.size)})`;
    label.hidden = false;
  } else {
    label.hidden = true;
  }
}

document.querySelectorAll(".dropzone").forEach((dropzone) => {
  const input = dropzone.querySelector('input[type="file"]');
  input?.addEventListener("change", () => updateDropzoneFile(dropzone));

  ["dragenter", "dragover"].forEach((evt) =>
    dropzone.addEventListener(evt, (e) => {
      e.preventDefault();
      dropzone.classList.add("dropzone-active");
    }),
  );
  ["dragleave", "dragend", "drop"].forEach((evt) =>
    dropzone.addEventListener(evt, (e) => {
      e.preventDefault();
      dropzone.classList.remove("dropzone-active");
    }),
  );
  dropzone.addEventListener("drop", (e) => {
    const file = e.dataTransfer?.files?.[0];
    if (file && input) {
      input.files = e.dataTransfer.files;
      updateDropzoneFile(dropzone);
    }
  });
});

// --- Reveal password fields when "password-protect" is checked ---
document.addEventListener("change", (e) => {
  if (e.target.id !== "encrypt-toggle") return;
  const fields = e.target.closest("form")?.querySelector(".encrypt-fields");
  if (fields) fields.hidden = !e.target.checked;
});

// --- Encrypted upload/paste/shorten submission (bypasses HTMX for these) ---
const ENCRYPTABLE_FORM_IDS = ["upload-form", "paste-form", "shorten-form"];

async function readPlaintext(form) {
  if (form.id === "upload-form") {
    const file = form.querySelector("#file")?.files?.[0];
    if (!file) throw new Error("choose a file first");
    const name = form.querySelector("#filename")?.value?.trim() || file.name;
    return { bytes: new Uint8Array(await file.arrayBuffer()), filename: name };
  }
  if (form.id === "paste-form") {
    const content = form.querySelector("#content")?.value ?? "";
    return { bytes: new TextEncoder().encode(content), filename: "paste.txt" };
  }
  if (form.id === "shorten-form") {
    const url = form.querySelector("#url")?.value ?? "";
    if (!url) throw new Error("enter a URL first");
    return { bytes: new TextEncoder().encode(url), filename: "shortened-url.txt" };
  }
  throw new Error("unknown form");
}

function renderFlash(container, ok, message, url) {
  const div = document.createElement("div");
  div.className = `flash ${ok ? "flash-ok" : "flash-error"}`;
  const p = document.createElement("p");
  p.textContent = message;
  div.appendChild(p);
  if (url) {
    const wrap = document.createElement("div");
    wrap.className = "flash-url";
    const input = document.createElement("input");
    input.type = "text";
    input.readOnly = true;
    input.value = url;
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "copy-btn";
    btn.dataset.copy = url;
    btn.textContent = "Copy";
    wrap.append(input, btn);
    div.appendChild(wrap);
  }
  container.replaceChildren(div);
}

async function submitEncrypted(form) {
  const resultEl = form.parentElement.querySelector("#result");
  const password = form.querySelector("#password")?.value ?? "";
  const confirmPassword = form.querySelector("#password-confirm")?.value ?? "";

  if (!password || password !== confirmPassword) {
    if (resultEl) renderFlash(resultEl, false, "Passwords do not match.");
    return;
  }

  let plaintext, filename;
  try {
    ({ bytes: plaintext, filename } = await readPlaintext(form));
  } catch (err) {
    if (resultEl) renderFlash(resultEl, false, err.message);
    return;
  }

  const envelope = await encryptEnvelope(password, plaintext);
  const blob = new Blob([envelope], { type: "application/octet-stream" });

  const fd = new FormData();
  fd.append("file", blob, `${filename}.enc`);
  const expire = form.querySelector("#expire")?.value;
  if (expire) fd.append("expire", expire);
  if (form.querySelector('input[name="oneshot"]')?.checked) fd.append("oneshot", "true");

  const endpoint = form.getAttribute("hx-post");
  try {
    const resp = await fetch(endpoint, {
      method: "POST",
      headers: { "X-CSRF-Token": csrfToken() },
      body: fd,
    });
    const html = await resp.text();
    if (resultEl) resultEl.innerHTML = html;
  } catch (err) {
    if (resultEl) renderFlash(resultEl, false, `Upload failed: ${err.message}`);
  }
}

document.addEventListener(
  "submit",
  (e) => {
    const form = e.target;
    if (!ENCRYPTABLE_FORM_IDS.includes(form.id)) return;
    if (!form.querySelector("#encrypt-toggle")?.checked) return;
    // Capture-phase + stopPropagation so HTMX's own (bubble-phase) submit
    // handler on this same form never runs for the encrypted path.
    e.preventDefault();
    e.stopPropagation();
    submitEncrypted(form);
  },
  true,
);

// --- Decrypt page ---
// One-shot content can only be fetched once, so the ciphertext of the last
// fetched link is kept and reused when the user retries another password.
let fetchedEnvelope = null; // { link, bytes }

// Accepts a raw rustypaste link or a Watari share link (…/decrypt?url=…).
function pasteLinkFrom(value) {
  const trimmed = value.trim();
  try {
    const u = new URL(trimmed);
    if (u.origin === location.origin && u.pathname === "/decrypt" && u.searchParams.has("url")) {
      return u.searchParams.get("url");
    }
  } catch {
    // Not a URL; /decrypt/fetch rejects it with a clear status.
  }
  return trimmed;
}

async function fetchEnvelope(link) {
  if (fetchedEnvelope?.link === link) return fetchedEnvelope.bytes;
  let resp;
  try {
    resp = await fetch(`/decrypt/fetch?url=${encodeURIComponent(link)}`);
  } catch {
    throw new Error("Could not reach Watari. Check your connection and try again.");
  }
  if (resp.status === 422) {
    throw new Error("That link doesn't point at this Watari's paste server.");
  }
  if (!resp.ok) {
    throw new Error(
      `Could not fetch the content (${resp.status}). It may have expired, been deleted, ` +
        "or been a one-shot link that was already opened.",
    );
  }
  const bytes = new Uint8Array(await resp.arrayBuffer());
  fetchedEnvelope = { link, bytes };
  return bytes;
}

document.addEventListener("submit", async (e) => {
  const form = e.target;
  if (form.id !== "decrypt-form") return;
  e.preventDefault();

  const resultEl = document.getElementById("decrypt-result");
  if (!resultEl) return;
  const link = pasteLinkFrom(form.querySelector("#decrypt-link")?.value ?? "");
  const password = form.querySelector("#decrypt-password")?.value ?? "";
  resultEl.textContent = "Decrypting…";

  let envelope;
  try {
    envelope = await fetchEnvelope(link);
  } catch (err) {
    renderFlash(resultEl, false, err.message);
    return;
  }
  try {
    renderDecrypted(resultEl, await decryptEnvelope(password, envelope));
  } catch {
    renderFlash(resultEl, false, "Decryption failed: wrong password, or this isn't Watari-encrypted content.");
  }
});

// Decrypted short URLs are a single http(s) URL; anything else stays plain text.
function asHttpUrl(text) {
  const trimmed = text.trim();
  if (/\s/.test(trimmed)) return null;
  try {
    const u = new URL(trimmed);
    return u.protocol === "http:" || u.protocol === "https:" ? u : null;
  } catch {
    return null;
  }
}

function renderDecrypted(container, bytes) {
  if (!container) return;
  container.replaceChildren();

  let text = null;
  try {
    text = new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  } catch {
    // Not valid UTF-8 text; treat as binary.
  }

  const url = text !== null ? asHttpUrl(text) : null;
  if (url) {
    const a = document.createElement("a");
    a.href = url.href;
    a.rel = "noopener noreferrer";
    a.textContent = url.href;
    const p = document.createElement("p");
    p.append("Decrypted link: ", a);
    container.appendChild(p);
  } else if (text !== null) {
    const pre = document.createElement("pre");
    pre.textContent = text;
    container.appendChild(pre);
  } else {
    const blob = new Blob([bytes]);
    const a = document.createElement("a");
    a.href = URL.createObjectURL(blob);
    a.download = "decrypted-file";
    a.textContent = "Download decrypted file";
    container.appendChild(a);
  }
}
