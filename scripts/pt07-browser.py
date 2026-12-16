"""Exercise packaged PT-07 WASM, real cookie/WSS and an isolated PostgreSQL service."""
import base64
import hashlib
import os
import secrets
import subprocess
import sys
import tempfile
from importlib import import_module
from pathlib import Path
from urllib.parse import urlsplit

from playwright.sync_api import expect, sync_playwright

server = import_module("task22-server")
package = import_module("package-pwa").package


def submit(page, password, code=None):
    page.fill("#handle", "Practice_7")
    page.fill("#password", password)
    if code:
        page.fill("#code", code)
    page.press("#password", "Enter")


def connected(page, name="practice_7"):
    expect(page.locator("#identity")).to_have_text(name)
    expect(page.locator("#connection")).to_have_attribute("data-live", "true")


def exercise(browser, url, sql, output):
    ctx = browser.new_context(locale="en-US", viewport={"width": 1280, "height": 800})
    errors, requests, sockets = [], [], []
    ctx.on("weberror", lambda error: errors.append(error.error.name))
    ctx.on("request", lambda r: requests.append(r.url))
    ctx.on("page", lambda p: p.on("websocket", lambda ws: sockets.append(ws.url)))
    app = ctx.new_page()
    app.goto(url + "/#profile")
    expect(app.locator("#worker")).to_have_text("compat", timeout=12000)
    link = app.locator('a[href="/account.html"]')
    expect(link).to_have_count(1)
    assert not any("/account" in x or "/v1/" in x for x in requests)
    with ctx.expect_page() as tab:
        link.click()
    page = tab.value
    page.set_default_timeout(8000)
    expect(page.locator("#create")).to_be_visible()
    assert page.evaluate("window.opener === null && crossOriginIsolated")
    page.screenshot(path=output / "account.png")
    page.click("#show")
    expect(page.locator("#password")).to_have_attribute("type", "text")
    page.click("#show")
    page.click("#create")
    password = secrets.token_urlsafe(24)
    page.fill("#handle", "xy")
    page.fill("#password", password)
    page.press("#password", "Enter")
    expect(page.locator("#message")).to_contain_text("3–24")
    submit(page, "short")
    expect(page.locator("#message")).to_contain_text("12 characters")
    assert not page.input_value("#password")
    submit(page, password)
    page.wait_for_selector("#recovery")
    code = page.inner_text("#recovery")
    assert len(code) == 43
    page.click("#saved")
    connected(page)
    assert not page.locator("#recovery").count()
    cookie, = ctx.cookies()
    assert cookie["name"] == "__Host-chessrust" and cookie["secure"] and cookie["httpOnly"]
    assert cookie["sameSite"] == "Strict" and not page.evaluate("document.cookie")
    page.reload()
    connected(page)
    assert code not in page.content()
    assert page.evaluate("!localStorage.length && !sessionStorage.length")
    assert sockets and all(x == url.replace("https:", "wss:") + "/v1/ws" for x in sockets)
    print("Profile entry, route isolation, username validation, signup, HttpOnly reload and real WSS")
    second = browser.new_context(locale="vi-VN", viewport={"width": 320, "height": 640},
                                 color_scheme="dark", has_touch=True)
    mobile = second.new_page()
    mobile.set_default_timeout(8000)
    mobile.goto(url + "/account.html")
    expect(mobile.locator("h1")).to_have_text("Đăng nhập")
    assert mobile.evaluate("document.documentElement.scrollWidth<=innerWidth")
    mobile.screenshot(path=output / "mobile.png", full_page=True)
    mobile.click("#create")
    submit(mobile, password)
    expect(mobile.locator("#message")).to_contain_text("đã được sử dụng")
    mobile.click("#login")
    submit(mobile, password + "wrong")
    expect(mobile.locator("#message")).to_contain_text("Kiểm tra tên")
    mobile.click("#recover")
    new = secrets.token_urlsafe(24)
    submit(mobile, new, code)
    mobile.wait_for_selector("#recovery")
    assert mobile.inner_text("#recovery") != code
    assert mobile.evaluate("document.documentElement.scrollWidth<=innerWidth")
    mobile.click("#saved")
    connected(mobile)
    page.click("#refresh")
    expect(page.locator("#message")).to_contain_text("Session ended")
    page.click("#recover")
    submit(page, password, code)
    expect(page.locator("#message")).to_contain_text("Check your username")
    page.click("#login")
    submit(page, new)
    connected(page)
    page.click("#revoke")
    page.click("#cancel")
    connected(page)
    page.click("#revoke")
    page.click("#confirm")
    expect(page.locator("#message")).to_have_text("Signed out.")
    expect(mobile.locator("#retry")).to_be_visible(timeout=22000)
    assert not mobile.locator("#identity").count()
    mobile.click("#retry")
    expect(mobile.locator("#guest")).to_be_visible()
    second.close()
    print("EN/VI, touch, narrow dark layout, duplicate signup, wrong password, recovery rotation and revoke all")
    page.click("#guest")
    connected(page, "Guest")
    assert not page.locator("#revoke").count()
    sql("UPDATE chess.sessions SET expires_at=now()+interval '3 seconds'", "task22")
    page.reload()
    connected(page, "Guest")
    expect(page.locator("#message")).to_contain_text("expired", timeout=7000)
    submit(page, new)
    connected(page)
    ctx.set_offline(True)
    page.click("#logout")
    expect(page.locator("#message")).to_contain_text("Couldn’t confirm")
    ctx.set_offline(False)
    page.click("#retry")
    connected(page)
    page.click("#logout")
    expect(page.locator("#message")).to_have_text("Signed out.")
    assert not ctx.cookies()
    assert app.url.endswith("#profile")
    app.goto(url + "/#settings")
    expect(link).to_have_count(1)
    app.locator("#install").click()
    expect(app.locator("#install-status")).to_have_text("Offline copy installed", timeout=15000)
    paths = app.evaluate("""async () => (await Promise.all((await caches.keys()).map(async key =>
        (await (await caches.open(key)).keys()).map(r => new URL(r.url).pathname)))).flat()""")
    assert "/account.html" in paths and not any(p.startswith(("/v1/", "/v2/")) for p in paths)
    ctx.set_offline(True)
    assert app.reload().from_service_worker
    expect(app.locator("#worker")).to_have_text("compat")
    assert page.reload().from_service_worker
    expect(page.locator("#retry")).to_be_visible()
    assert not errors, errors
    assert all(x.startswith(url + "/") and not urlsplit(x).query for x in requests)
    print("Guest expiry, failed logout retained, logout, installed offline worker, static-only cache, no external requests")
    ctx.close()


def main():
    binary, pg, openssl, dist, account, output = map(Path, sys.argv[1:])
    output.mkdir(exist_ok=True, parents=True)
    binary = binary.resolve()
    with tempfile.TemporaryDirectory(prefix="chessrust-pt07-") as temp:
        root = Path(temp)
        cert, key = root / "cert.pem", root / "key.pem"
        server.run(openssl, "req", "-x509", "-newkey", "rsa:2048", "-noenc", "-days", "1",
                   "-subj", "/CN=ChessRust loopback", "-addext", "subjectAltName=IP:127.0.0.1",
                   "-keyout", key, "-out", cert)
        public = subprocess.check_output([openssl, "pkey", "-in", key, "-pubout", "-outform", "DER"])
        pin = base64.b64encode(hashlib.sha256(public).digest()).decode()
        with server.postgres(root, pg) as (pg, url, sql):
            listen = f"127.0.0.1:{server.port()}"
            origin = "https://" + listen
            package(dist, root / "site", account, origin)
            env = os.environ | {"CHESSRUST_LISTEN": listen, "CHESSRUST_ORIGIN": origin,
                                "CHESSRUST_TLS_CERT": str(cert), "CHESSRUST_TLS_KEY": str(key),
                                "CHESSRUST_SITE": str(root / "site"), "DATABASE_URL": url("task22")}
            server.run(binary, "migrate", env=env)
            server.run(server.pg_bin(pg, "psql"), "-Xw", "-d", url("task22"), "-v", "runtime=task22_service",
                       "-f", "crates/chess-server/migrations/runtime-grants.psql")
            env["DATABASE_URL"] = url("task22", "task22_service")
            with server.service(binary, env, listen), sync_playwright() as pw:
                browser = pw.chromium.launch(args=["--ignore-certificate-errors-spki-list=" + pin])
                try:
                    exercise(browser, origin, sql, output)
                finally:
                    browser.close()


if __name__ == "__main__":
    main()
