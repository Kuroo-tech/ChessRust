"""Real Chromium local claim, recovery and temporary-game regression cases."""
from importlib import import_module
from pathlib import Path
from game_fixture import read_game
import sys

from playwright.sync_api import expect, sync_playwright

out = Path(sys.argv[2])
out.mkdir(parents=True, exist_ok=True)


def open_game(context):
    page = context.new_page()
    page.set_default_timeout(6000)
    page.goto(url)
    expect(page.locator("#worker")).to_have_text("compat")
    return page


def saved(page):
    if page.locator("#practice-game").count():
        adv = page.locator("#practice-game details.game-advanced")
        if adv.count() and adv.first.get_attribute("open") is None:
            adv.first.locator("summary").click()
    expect(page.locator("#local-save-status")).to_have_text("Saved on this device")


def open_advanced(page, timeout=6000):
    adv = page.locator("#practice-game details.game-advanced")
    expect(adv).to_be_visible(timeout=timeout)
    if adv.first.get_attribute("open") is None:
        adv.first.locator("summary").click()


def open_play(page, local=True, variant=None, color=None):
    page.evaluate(f"location.hash = '{'play/local' if local else 'play'}'")
    scope = page.locator("#local-play-workspace" if local else "#play-workspace")
    expect(scope).to_be_visible()
    if variant is not None:
        label = "Chess960" if variant == "960" else "Standard"
        scope.get_by_role("button", name=label, exact=True).click()
    if color is not None:
        scope.get_by_role("button", name=color.title(), exact=True).click()


def move(page, uci):
    open_advanced(page)
    page.locator("#practice-move").select_option(uci)
    saved(page)


def draft(page, name, last):
    with page.expect_download() as pending:
        page.locator("#export-draft").click()
    path = out / (name + ".json")
    pending.value.save_as(path)
    assert last in path.read_text()
    with browser.new_context(locale="en-US") as clean:
        other = open_game(clean)
        other.evaluate("location.hash='library'")
        other.locator("#library-transfer summary").click()
        other.get_by_label("Preview backup recovery").set_input_files(path)
        other.get_by_role("button", name="Confirm import").click()
        expect(other.locator("#library-transfer-status")).to_have_text("Import committed")
        other.reload()
        if name != "final":
            other.evaluate("location.hash = 'play/local'")
            other.locator("[data-recover-id]").first.click()
            expect(other.locator("#resume-game")).to_be_visible()
    print("Clean import", name, last)


def legacy_case(page):
    # Simulate a historical impossible claim in both committed game and index.
    game_id=page.evaluate("""async()=>{
        const request=req=>new Promise((resolve,reject)=>{
            req.onsuccess=()=>resolve(req.result); req.onerror=()=>reject(req.error)
        });
        const db=await request(indexedDB.open("chess_rust_db"));
        const tx=db.transaction("repository","readwrite");
        const store=tx.objectStore("repository");
        let id;
        for(const key of await request(store.getAllKeys())){
            if(!key.startsWith("record/game/")&&!key.startsWith("library/"))continue;
            const row=JSON.parse(await request(store.get(key)));
            if(row.data.outcome?.reason?.Claimed==="ThreefoldRepetition"){
                row.data.outcome.reason.Claimed="FiftyMove";
                id=row.id;
                store.put(JSON.stringify(row),key);
            }
        }
        await new Promise(r=>tx.oncomplete=r);
        db.close();
        return id;
    }""")
    assert game_id
    page.evaluate("location.hash='library'")
    expect(page.locator("#library code")).to_have_text(game_id)
    page.locator("#library-transfer summary").click()
    page.get_by_role("button",name="Prepare local backup").click()
    with page.expect_download() as download:
        page.get_by_role("button",name="Download chessrust-backup.json").click()
    backup=download.value.path()
    assert "FiftyMove" in backup.read_text()
    with browser.new_context(locale="en-US") as ctx:
        p=open_game(ctx)
        p.evaluate("location.hash='library'")
        p.locator("#library-transfer summary").click()
        p.get_by_label("Preview backup recovery").set_input_files(backup)
        expect(p.locator("#library-transfer-status")).to_contain_text("Invalid")
        expect(p.get_by_role("button",name="Confirm import")).to_have_count(0)
    print("Isolated legacy claim, export retained original, clean import rejected")


def claims(variant, count):
    with browser.new_context(locale="en-US", viewport={"width": 320 if variant=="960" else 1280, "height":800}) as ctx:
        p = open_game(ctx)
        open_play(p, local=True, variant=variant)
        p.locator("#start-hotseat").click()
        saved(p)
        a = p.locator("#practice-move option").evaluate_all("a=>a.find(x=>x.textContent.startsWith('N')).value")
        b = a[0]+"8"+a[2]+"6"
        sequence = [a,b,a[2:]+a[:2],b[2:]+b[:2]]*4
        for uci in sequence[:count]:
            move(p, uci)
        if count < 16:
            p.locator("#claim-draw").click()
            expect(p.locator("#claim-move")).to_be_focused()
            p.keyboard.press("Escape")
            p.locator("#claim-draw").click()
            if count == 7:
                expect(p.locator("#submit-claim")).to_be_disabled()
                p.locator("#claim-move").select_option(sequence[7])
                p.screenshot(path=out/(variant+"-claim.png"))
            p.locator("#submit-claim").click()
            saved(p)
        expect(p.locator("#local-verdict")).to_contain_text("Fivefold" if count==16 else "Threefold")
        expect(p.locator("#practice-game .moves li")).to_have_count(count)
        print(variant, count, p.locator("#local-verdict").inner_text())
        if variant == "standard" and count == 7:
            legacy_case(p)


with sync_playwright() as runner, import_module("task12-browser").serve(sys.argv[1]) as url:
    browser = runner.chromium.launch()
    with browser.new_context(locale="en-US") as c:
        p = open_game(c)
        open_play(p)
        p.locator("#start-hotseat").click()
        drawer = p.locator("#practice-game details.game-advanced")
        expect(drawer).to_be_visible()
        expect(p.locator("#local-save-status")).to_have_text("Saved on this device")
        # Dispatch before the browser delivers its deferred details toggle.
        drawer.evaluate("""async d => {
            d.querySelector('summary').click();
            // Flush the reactive property inside this task, before the queued toggle event.
            await Promise.resolve();
            const moves = d.querySelector('#practice-move');
            if (!d.open || moves.disabled) throw Error('inaccessible keyboard selector');
            moves.value = 'e2e4';
            moves.dispatchEvent(new Event('change', {bubbles:true}));
        }""")
        expect(p.locator("#practice-game .moves li").first).to_have_text("e4")
        expect(p.locator("#practice-move")).to_be_visible()
        p.locator("#practice-move").select_option("e7e5")
        expect(p.locator("#practice-game .moves li")).to_have_count(2)
        expect(p.locator("#practice-move")).to_be_visible()
        drawer.locator("summary").press("Enter")
        expect(p.locator("#practice-move")).to_be_hidden()
        drawer.locator("summary").press("Space")
        expect(p.locator("#practice-move")).to_be_visible()
        saved(p)
        assert read_game(p)[1] == ["e2e4", "e7e5"]
        print("Immediate keyboard selection persisted through two plies and keyboard toggles")
    for variant in ("standard", "960"):
        for count in (7,8,16):
            claims(variant, count)
    with browser.new_context(locale="en-US") as c:
        c.add_init_script('Object.defineProperty(navigator,"locks",{value:undefined})')
        a = open_game(c)
        open_play(a, local=True)
        a.locator("#start-hotseat").click()
        saved(a)
        move(a,"e2e4")
        b = open_game(c)
        open_play(b, local=True)
        b.locator("[data-recover-id]").first.click()
        b.locator("#resume-game").click()
        saved(b)
        move(b,"e7e5")
        b.close()
        open_advanced(a)
        a.locator("#practice-move").select_option("c7c5")
        expect(a.locator("#local-save-status")).to_contain_text("Unsaved")
        a.screenshot(path=out/"conflict.png")
        draft(a, "conflict", "c7c5")
        a.locator("#compare-game").click()
        expect(a.locator("#keep-draft")).to_be_focused()
        expect(a.locator("dialog[open]")).to_contain_text("c5")
        expect(a.locator("dialog[open]")).to_contain_text("e7e5")
        a.screenshot(path=out/"compare.png")
        a.keyboard.press("Escape")
        expect(a.locator("#export-draft")).to_be_visible()
        a.locator("#compare-game").click()
        expect(a.locator("#keep-draft")).to_be_focused()
        a.locator("#discard-draft").click()
        expect(a.locator("#resume-game")).to_be_visible()
        expect(a.locator("#practice-game .moves")).to_contain_text("e5")
        print("Confirmed recovery retained e5")
    with browser.new_context(locale="en-US") as c:
        c.add_init_script('Object.defineProperty(navigator,"locks",{value:undefined})')
        a = open_game(c)
        open_play(a, local=True)
        a.locator("#start-hotseat").click()
        saved(a)
        move(a,"e2e4")
        b = open_game(c)
        open_play(b, local=True)
        b.locator("[data-recover-id]").first.click()
        b.locator("#resume-game").click()
        saved(b)
        move(b,"e7e5")
        a.locator("#resign-practice").click()
        a.locator("#confirm-end-game").click()
        expect(a.locator("#local-save-status")).to_contain_text("Unsaved")
        a.locator("#compare-game").click()
        expect(a.locator("#keep-draft")).to_be_focused()
        b.locator("#resign-practice").click()
        b.locator("#confirm-end-game").click()
        saved(b)
        a.locator("#discard-draft").click()
        expect(a.locator("#arena-status")).to_contain_text("changed again")
        expect(a.locator("#export-draft")).to_be_visible()
        a.locator("#compare-game").click()
        expect(a.locator("#keep-draft")).to_be_focused()
        a.locator("#discard-draft").click()
        expect(a.locator("#review-status")).to_have_text("Ready to review")
        print("Stale finalization, winner changed during confirmation, final reloaded")
    with browser.new_context(locale="en-US") as c:
        c.add_init_script("""const open=IDBFactory.prototype.open;
        IDBFactory.prototype.open=function(name,...args){
          if(name==='chess_rust_db')throw new DOMException('fixture','SecurityError');
          return open.call(this,name,...args)}""")
        p = open_game(c)
        open_play(p, local=True)
        p.locator("#start-hotseat").click()
        open_advanced(p)
        p.locator("#play-temporary").click()
        p.locator("#practice-move").select_option("e2e4")
        expect(p.locator("#local-save-status")).to_contain_text("Not saved")
        p.screenshot(path=out/"temporary.png")
        draft(p, "active", "e2e4")
        p.locator("#resign-practice").click()
        p.locator("#confirm-end-game").click()
        expect(p.locator("#local-verdict")).to_contain_text("Resignation")
        draft(p, "final", "e2e4")
    with browser.new_context(locale="en-US") as c:
        p = open_game(c)
        p.evaluate("location.hash='train'")
        p.locator("#trainer a[href='#library']").click()
        expect(p.locator("#library")).to_be_visible()
        print("Empty trainer opens Library")
    with browser.new_context(locale="en-US") as c:
        c.add_init_script("""const put=IDBObjectStore.prototype.put;
        window.pending=[];
        IDBObjectStore.prototype.put=function(value,key){
            if (String(key).startsWith('record/active_game/')) {
                const tx=this.transaction;
                if(window.failure==="capacity" || window.failure==="permission"){
                    const error=window.failure==="capacity"?"QuotaExceededError":"SecurityError";
                    window.failure=null;
                    throw new DOMException("fixture",error);
                }
                const result=put.apply(this,arguments);
                if(window.failure==="abort"){window.failure=null; tx.abort()}
                if(window.hold)tx.held=true;
                return result;
            }
            return put.apply(this,arguments);
        };
        const d=Object.getOwnPropertyDescriptor(IDBTransaction.prototype,'oncomplete');
        Object.defineProperty(IDBTransaction.prototype,'oncomplete',{...d,set(fn){
            return d.set.call(this,fn ? e=>this.held ? pending.push(()=>fn.call(this,e)) : fn.call(this,e) : fn);
        }});""")
        p = open_game(c)
        open_play(p, local=True)
        p.locator("#start-hotseat").click()
        saved(p)
        p.evaluate("window.hold=true")
        open_advanced(p)
        p.locator("#practice-move").select_option("e2e4")
        p.wait_for_function("pending.length===1")
        p.locator("#practice-move").select_option("e7e5")
        status = p.locator("#local-save-status")
        expect(status).to_have_text("Saving")
        p.evaluate("pending.shift()()")
        p.wait_for_function("pending.length===1")
        expect(status).to_have_text("Saving")
        p.evaluate("window.hold=false; pending.shift()()")
        saved(p)
        assert read_game(p)[1]==["e2e4","e7e5"]
        print("Both transaction completions required for Saved")
        for error,uci in [("abort","g1f3"),("capacity","b8c6"),("permission","f1c4")]:
            before=read_game(p)
            p.evaluate("failure=>window.failure=failure", error)
            open_advanced(p)
            p.locator("#practice-move").select_option(uci)
            expect(status).to_contain_text("Unsaved")
            assert read_game(p)==before
            if error=="permission":
                p.locator("#play-temporary").click()
                open_advanced(p)
                p.locator("#practice-move").select_option("g8f6")
                expect(status).to_contain_text("Not saved")
                assert read_game(p)==before
            else:
                expect(p.locator("#play-temporary")).to_have_count(0)
                p.locator("#retry-save").click()
                saved(p)
                assert read_game(p)[1]==before[1]+[uci]
            print("Preserved saved game",error)
    with browser.new_context(locale="en-US") as c:
        p = c.new_page()
        p.goto(url+"/"+next(Path(sys.argv[1]).glob("*.css")).name)
        p.evaluate("""()=>new Promise(resolve=>{
            const req=indexedDB.open('chess_rust_db',2);
            req.onsuccess=()=>{req.result.close();resolve(true)};
        })""")
        p = open_game(c)
        open_play(p, local=True)
        p.locator("#start-hotseat").click()
        open_advanced(p)
        expect(p.locator("#local-save-status")).to_contain_text("version unsupported")
        expect(p.locator("#play-temporary, #retry-save")).to_have_count(0)
        assert p.evaluate("async()=> (await indexedDB.databases()).find(x=>x.name==='chess_rust_db').version")==2
        print("Version 2 refused without fallback")
    with browser.new_context(locale="en-US", viewport={"width":390,"height":844},has_touch=True) as c:
        c.add_init_script("""const open=IDBFactory.prototype.open; window.gameWrites=0;
        IDBFactory.prototype.open=function(name,...args){
            if(name==='chess_rust_db'&&!window.allow)throw new DOMException("fixture","SecurityError");
            return open.call(this,name,...args)
        };
        const put=IDBObjectStore.prototype.put;
        IDBObjectStore.prototype.put=function(v,k){
            if(String(k).startsWith("record/"))gameWrites++;
            return put.apply(this,arguments);
        }""")
        p=open_game(c)
        c.set_offline(True)
        open_play(p, local=False, color="white")
        p.locator("#find-opponent").tap()
        open_advanced(p, timeout=15000)
        p.locator("#play-temporary").tap(timeout=15000)
        p.evaluate("window.allow=true")
        p.locator("#practice-move").select_option("e2e4")
        expect(p.locator("#practice-game .moves li")).to_have_count(2,timeout=15000)
        p.evaluate("location.hash='library'")
        expect(p.get_by_text("Temporary game · Download",exact=False)).to_be_visible()
        p.evaluate("location.hash='game'")
        p.locator("#resign-practice").tap()
        p.locator("#confirm-end-game").tap()
        expect(p.locator("#local-save-status")).to_contain_text("Not saved")
        assert p.evaluate("gameWrites")==0
        print("Temporary AI, permissions restored, across routes, no game/profile writes")
    with browser.new_context(locale="vi-VN",viewport={"width":320,"height":640},has_touch=True,
                             color_scheme="dark", reduced_motion="reduce") as c:
        p=open_game(c)
        p.evaluate("location.hash = 'play/local'")
        p.locator("#start-hotseat").tap()
        open_advanced(p)
        for uci in "g1f3 g8f6 f3g1 f6g8 g1f3 g8f6 f3g1".split():
            p.locator("#practice-move").select_option(uci)
            expect(p.locator("#local-save-status")).to_have_text("Đã lưu trên thiết bị này")
        p.locator("#claim-draw").tap()
        p.locator("#claim-move").select_option("f6g8")
        expect(p.locator("#submit-claim")).to_contain_text("Ng8")
        expect(p.locator("#submit-claim")).to_be_in_viewport()
        p.screenshot(path=out/"vi-claim.png")
        p.locator("#submit-claim").tap()
        expect(p.locator("#local-verdict")).to_contain_text("Lặp thế ba lần")
        print("Vietnamese touch claim, 320x640 dark")
    browser.close()
