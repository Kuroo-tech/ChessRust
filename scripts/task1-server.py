"""Exercise local HTTPS, a valid WSS upgrade, and an invalid Origin."""
import asyncio
import http.client
import select
import ssl
import subprocess
import tempfile
import urllib.request
from pathlib import Path

from websockets.asyncio.client import connect


async def exercise_websocket(address, origin, context):
    for message, expected in [("task1:ping", "task1:pong"), ("other", "task1:reject")]:
        async with connect(f"wss://{address}/ws", origin=origin, ssl=context,
                           proxy=None, open_timeout=10, close_timeout=2) as websocket:
            await websocket.send(message)
            assert await asyncio.wait_for(websocket.recv(), timeout=5) == expected


def main():
    with tempfile.TemporaryDirectory(prefix="chessrust-task1-tls-") as directory:
        cert, key = (Path(directory) / filename for filename in ("cert.pem", "key.pem"))
        subprocess.run([
            "openssl", "req", "-x509", "-newkey", "rsa:2048", "-noenc", "-days", "1",
            "-subj", "/CN=ChessRust Task 1 loopback",
            "-addext", "subjectAltName=IP:127.0.0.1", "-keyout", key, "-out", cert
        ], check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        context = ssl.create_default_context(cafile=cert)
        process = subprocess.Popen(
            ["target/debug/chess-server", cert, key], stdout=subprocess.PIPE, text=True
        )
        try:
            assert select.select([process.stdout], [], [], 10)[0], "Server readiness timeout"
            ready = process.stdout.readline().strip()
            assert ready.startswith("ready:127.0.0.1:"), ready
            address = ready.removeprefix("ready:")
            origin = f"https://{address}"
            with urllib.request.urlopen(f"{origin}/health", context=context, timeout=5) as response:
                assert (response.status, response.read()) == (200, b"task1:ok")
            print("HTTPS health 200 with trusted loopback fixture certificate")
            asyncio.run(exercise_websocket(address, origin, context))
            print("WSS accepted correct origin, echoed valid probe and rejected invalid message")
            headers = {
                "Connection": "Upgrade", "Upgrade": "websocket",
                "Sec-WebSocket-Key": "dGhlIHNhbXBsZSBub25jZQ==", "Sec-WebSocket-Version": "13",
            }
            for origins in ({}, {"Origin": "https://unrelated.invalid"}):
                rejected = http.client.HTTPSConnection(address, context=context, timeout=10)
                try:
                    rejected.request("GET", "/ws", headers=headers | origins)
                    response = rejected.getresponse()
                    assert response.status == 403, (response.status, response.read())
                finally:
                    rejected.close()
            print("WSS upgrade rejected missing and wrong Origin with HTTP 403")
        finally:
            process.terminate()
            try:
                process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()


if __name__ == "__main__":
    main()
