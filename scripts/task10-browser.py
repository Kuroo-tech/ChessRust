"""Exercise deployed bot choices, reducer admission timing and offline requests in Chromium."""
import argparse
import json
from pathlib import Path
import runpy
from urllib.parse import urlparse

import chess
from playwright.sync_api import expect, sync_playwright

WIRE = runpy.run_path("scripts/task10-wire.py")
LAB = WIRE["browser_lab"]()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("dist", type=Path)
    parser.add_argument("binary", type=Path)
    args = parser.parse_args()
    with LAB["serve"](args.dist) as url, sync_playwright() as playwright:
        browser = playwright.chromium.launch(executable_path="/usr/bin/chromium")
        context = browser.new_context()
        context.add_init_script(LAB["PROXY"])
        page = context.new_page()
        requests = []
        context.on("request", lambda request: requests.append(request.url))
        LAB["startup"](page, url)
        WIRE["open_worker"](page, LAB)
        with WIRE["NativeWire"](args.binary, "fixed-node") as native:
            for job in WIRE["cases"]():
                reference = native(job)["payload"]
                reply = WIRE["browser_job"](page, job)
                WIRE["SCHEMA"].validate(reply)
                received = reply["payload"]
                for field in ("action", "policy_version", "nodes", "completed_depth",
                              "partial_fallback", "losing_streak", "play_at_ms"):
                    assert received[field] == reference[field], (field, received, reference)
                action = received["action"]
                if action["kind"] == "play":
                    search = job["payload"]["search"]
                    board = chess.Board(search["initial_fen"], chess960=search["variant"] == "chess960")
                    for uci in search["history"]:
                        board.push_uci(uci)
                    assert board.parse_uci(action["move"]) in board.legal_moves
                print(json.dumps({"variant": job["payload"]["search"]["variant"], **received}))

        request = WIRE["request"](
            target=2200, clocks=(5000, 20000))
        scramble = WIRE["browser_job"](page, request)["payload"]
        assert scramble["completed_depth"] == 2 and 150 <= scramble["play_at_ms"] <= 400
        expired = WIRE["browser_job"](page, WIRE["request"](job_ms=0))
        assert expired["kind"] == "error" and expired["payload"]["code"] == "deadline"
        print(f"Chromium {browser.version}, scramble {scramble}, expired turn rejected")

        # Hold an actual worker decision, then verify a delayed result cannot publish.
        page.evaluate("lab.hold = 'bot_decision'")
        page.locator("#practice").click()
        page.wait_for_function("() => lab.deliver.length === 1")
        page.evaluate("""() => {
            const held = lab.deliver.shift();
            const decision = JSON.parse(held.text);
            decision.payload.play_at_ms = Math.floor(performance.timeOrigin + performance.now()) - 10;
            decision.payload.deadline_ms = decision.payload.play_at_ms + 1;
            held.deliver(JSON.stringify(decision));
            lab.hold = '';
        }""")
        LAB["status"](page, "Search timed out")
        expect(page.locator("#search-result")).to_have_text("")
        LAB["startup"](page, url, reload=True)

        page.evaluate("lab.hold = 'bot_decision'")
        page.locator("#practice").click()
        page.wait_for_function("() => lab.deliver.length === 1")
        page.locator("#stop").click()
        page.evaluate("lab.workers[0].emit(lab.deliver.shift().text); lab.hold = ''")
        LAB["status"](page, "Cancelled")
        expect(page.locator("#search-result")).to_have_text("")
        expect(page.locator("#worker")).to_have_text("compat")
        page.wait_for_function("() => lab.workers.length >= 2 && lab.workers.at(-1).ready")
        context.set_offline(True)
        initial_requests = len(requests)
        page.evaluate("""() => {
            const output = document.querySelector('#search-result');
            const observer = new MutationObserver(() => {
                if (output.textContent) {
                    window.practiceRendered = performance.timeOrigin + performance.now();
                    observer.disconnect();
                }
            });
            observer.observe(output, {childList: true, subtree: true, characterData: true});
        }""")
        page.locator("#practice").click()
        LAB["status"](page, "Practice decision")
        move = page.locator("#search-result").text_content()
        assert chess.Board().parse_uci(move) in chess.Board().legal_moves
        assert len(requests) == initial_requests, requests
        assert all(urlparse(value).netloc == urlparse(url).netloc for value in requests)
        timing = page.evaluate("""() => {
            const replies = lab.workers.at(-1).replies.filter(text => text.startsWith('{')).map(JSON.parse);
            const decision = replies.find(reply => reply.kind === 'bot_decision').payload;
            const now = window.practiceRendered;
            return {after_due_ms: now - decision.play_at_ms, before_deadline: now < decision.deadline_ms};
        }""")
        assert timing["after_due_ms"] >= 0 and timing["before_deadline"]
        print(f"Local request origins only. Offline practice {move}, rendered {timing}. "
              "Cancelled and late replies did not publish.")
        browser.close()


if __name__ == "__main__":
    main()
