"""Compare installed navigation and reload with and without concurrent local launches."""
import base64
import hashlib
import json
import shutil
import ssl
import subprocess
import tempfile
from importlib import import_module
from pathlib import Path
from playwright.sync_api import sync_playwright, expect

pwa = import_module("task27-browser")


def sample(page, host, peers, reload):
    if not reload:
        page.goto("about:blank")
    for peer in peers:
        peer.reload(wait_until="commit")
    response = page.reload() if reload else page.goto(host.url)
    assert response.from_service_worker
    expect(page.locator("#worker")).to_have_text("compat")
    data = page.evaluate(r"""() => {
        const {start, ready} = lab.workers[0];
        return {ui: Number(document.querySelector('#ui-ms').textContent), start, ready,
                worker: ready-start, origin: performance.timeOrigin,
                online: performance.getEntriesByType('resource').filter(r =>
                    /account|\/v[12]\//.test(r.name)).length};
    }""")
    assert data["online"] == 0 and data["ready"] > 0
    for peer in peers:
        expect(peer.locator("#worker")).to_have_text("compat")
    return data


with tempfile.TemporaryDirectory() as temp, sync_playwright() as pw:
    root = Path(temp)
    key, cert = root / "key", root / "cert"
    openssl = shutil.which("openssl") or "C:/Program Files/Git/usr/bin/openssl.exe"
    subprocess.run([openssl, "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-subj", "/CN=127.0.0.1",
                    "-days", "1", "-keyout", key, "-out", cert], check=True, capture_output=True)
    public = subprocess.check_output([openssl, "pkey", "-in", key, "-pubout", "-outform", "DER"])
    pwa.pin = base64.b64encode(hashlib.sha256(public).digest()).decode()
    tls = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    tls.load_cert_chain(cert, key)
    with pwa.server(tls, "require-corp") as host:
        context, errors = pwa.launch(pw, root / "profile", host)
        page = context.new_page()
        pwa.install(page, host)
        context.set_offline(True)
        host.disconnect()
        peers = [context.new_page() for _ in range(3)]
        for tab in [page, *peers]:
            pwa.load(tab, host)
        runs = {}
        for i in range(30):
            for n in ([0,3] if i % 2 == 0 else [3,0]):
                for reload in [False, True]:
                    key = f"{n+1} tabs " + ("reload" if reload else "navigation")
                    measurement = sample(page, host, peers[:n], reload)
                    runs.setdefault(key, []).append(measurement)
        assert len({r["origin"] for rows in runs.values() for r in rows}) == 120
        assert not errors, errors
        context.close()
        for key, rows in runs.items():
            print(key, json.dumps({field:pwa.engine.percentiles([r[field] for r in rows])
                                   for field in ["ui","start","worker","ready"]}))
        print(json.dumps(runs))
