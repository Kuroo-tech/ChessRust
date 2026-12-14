import sys,json,statistics,importlib
sys.path.insert(0,"scripts")
from playwright.sync_api import sync_playwright,expect
with sync_playwright() as pw:
    browser=pw.chromium.launch()
    data={"base":[],"verified-dist":[]}
    for build in ["base","verified-dist","verified-dist","base"]:
        with importlib.import_module("task12-browser").serve("target/pr/"+build) as origin,browser.new_context(locale="en-US") as ctx:
            p=ctx.new_page()
            p.goto(origin)
            expect(p.locator("#worker")).to_have_text("compat")
            p.locator("#start-hotseat").click()
            expect(p.locator("#local-save-status")).to_have_text("Saved on this device")
            for move in "e2e4 e7e5 g1f3 b8c6 f1b5 a7a6 b5a4 g8f6 e1g1 f8e7 f1e1 b7b5 a4b3 d7d6 c2c3".split():
                data[build].append(p.evaluate("""uci=>new Promise((resolve,reject)=>{
                    const el=document.querySelector("#practice-move");
                    const status=document.querySelector("#local-save-status");
                    el.value=uci;
                    if(!el.value){reject(uci);return}
                    let saving=false;
                    const observer=new MutationObserver(()=>{
                        if(status.innerText==="Saving")saving=true;
                        if(saving&&status.innerText==="Saved on this device"){
                            observer.disconnect();resolve(performance.now()-t)
                        }
                    });
                    observer.observe(status,{childList:true,characterData:true,subtree:true});
                    const t=performance.now();
                    el.dispatchEvent(new Event("change",{bubbles:true}));
                    setTimeout(()=>reject("missing ACK"),5000)
                })""",move))
    print(json.dumps(data))
    for build,d in data.items():print(build,len(d),statistics.median(d),sorted(d)[28])
    browser.close()
