// Build prepends RELEASE (immutable exact paths, sizes, MIME types and SHA-256).
// Activation deliberately uses the browser's all-clients-closed barrier.
const prefix = "chessrust-core-";
const current = prefix + RELEASE.id;
const entries = new Map(RELEASE.files.map(file => [file.path, file]));
const checked = new Set();
let opened;

async function verified(response, file) {
    if (!response || response.status !== 200 || response.type !== "basic" ||
        response.redirected || response.url !== location.origin + file.path ||
        response.headers.get("Content-Type")?.split(";")[0] !== file.mime ||
        /private/i.test(response.headers.get("Cache-Control") || "") ||
        response.headers.has("Vary")) throw Error("Unsafe static response");
    const bytes = await response.clone().arrayBuffer();
    if (bytes.byteLength !== file.bytes) throw Error("Incomplete release");
    const hash = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
    if (Array.from(hash, n => n.toString(16).padStart(2, "0")).join("") !== file.sha256)
        throw Error("Release mismatch");
    return response;
}

async function stage() {
    // A rollback can reuse the intact previous generation without mutating it.
    const retained = await caches.has(current);
    const cache = await caches.open(current);
    if (retained) {
        try {
            for (const file of entries.values()) await verified(await cache.match(file.path), file);
            return;
        } catch {
            // Incomplete staging from an interrupted installation must be repaired.
        }
    }
    try {
        for (const file of entries.values()) {
            const request = new Request(file.path, {credentials: "omit", mode: "same-origin",
                redirect: "error", cache: "no-store", referrerPolicy: "no-referrer"});
            await cache.put(request, await verified(await fetch(request), file));
        }
        for (const file of entries.values()) await verified(await cache.match(file.path), file);
    } catch (error) {
        await caches.delete(current);
        throw error;
    }
}

self.addEventListener("install", event => event.waitUntil(stage()));

async function retire() {
    // Empty markers track activation order even when re-installing an older release.
    const active = "chessrust-live-";
    const names = await caches.keys();
    const previous = names.find(name => name.startsWith(active));
    await caches.open(active + RELEASE.id);
    for (const name of names) {
        if (name.startsWith(prefix) && name !== current && active + name.slice(prefix.length) !== previous)
            await caches.delete(name);
        if (name.startsWith(active) && name !== active + RELEASE.id) await caches.delete(name);
    }
}
self.addEventListener("activate", event => event.waitUntil(retire()));

self.addEventListener("fetch", event => {
    const request = event.request;
    const url = new URL(request.url);
    if (request.method !== "GET" || url.origin !== location.origin ||
        url.search || request.headers.has("Authorization") || request.headers.has("Range")) return;
    let path = url.pathname;
    if (request.mode === "navigate" && (path === "/" || /^\/opponents\/[a-z0-9-]{1,80}$/.test(path)))
        path = "/index.html";
    const file = entries.get(path);
    if (!file) return;
    event.respondWith((async () => {
        const cache = await (opened ||= caches.open(current));
        const response = await cache.match(path);
        if (!response) return Response.error();
        if (!checked.has(path)) {
            await verified(response, file);
            checked.add(path);
        }
        return response;
    })().catch(() => Response.error()));
});
