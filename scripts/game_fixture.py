"""Read an actual game through a new IndexedDB connection on each check."""
from playwright.sync_api import expect


def read_game(page):
    return page.evaluate("""async () => {
        const request = req => new Promise((resolve,reject) => {
            req.onsuccess = () => resolve(req.result);
            req.onerror = () => reject(req.error);
        });
        const db = await request(indexedDB.open("chess_rust_db"));
        try {
            const store = db.transaction("repository").objectStore("repository");
            const keys = await request(store.getAllKeys());
            const games = keys.filter(k => k.startsWith("record/active_game/"));
            if (games.length !== 1) throw Error("Expected one fixture game");
            const row = JSON.parse(await request(store.get(games[0])));
            return [row.id, row.data.moves.map(m => m.uci)];
        } finally { db.close(); }
    }""")


def seed_game(page, locale="en-US"):
    saved = {"en-US": "Saved on this device", "vi-VN": "Đã lưu trên thiết bị này"}
    page.evaluate("location.hash = 'play/local'")
    page.locator("#start-hotseat").click()
    page.locator("#practice-game .game-advanced summary").click()
    expect(page.locator("#local-save-status")).to_have_text(saved[locale])
    page.locator("#practice-move").select_option("e2e4")
    expect(page.locator("#local-save-status")).to_have_text(saved[locale])
    game = read_game(page)
    assert game[0] and game[1] == ["e2e4"], game
    return game
