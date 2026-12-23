"""Inspect the actual published 26.3 client class signatures; do not distribute the jar."""
import hashlib
import json
import subprocess
import tempfile
import urllib.request
from pathlib import Path

def download(url):
    with urllib.request.urlopen(url, timeout=120) as r:
        return r.read()

manifest = json.loads(download("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json"))
entry = next(v for v in manifest["versions"] if v["id"] == "26.3")
meta = json.loads(download(entry["url"]))
client = meta["downloads"]["client"]
data = download(client["url"])
assert hashlib.sha1(data).hexdigest() == client["sha1"]
checks = {
    "net.minecraft.client.Minecraft": ["getInstance();", " level;", " player;", " gameMode;", "hasSingleplayerServer();"],
    "net.minecraft.client.multiplayer.MultiPlayerGameMode": ["getPlayerMode();"],
    "net.minecraft.client.multiplayer.ClientLevel": ["getLevelData();"],
    "net.minecraft.client.multiplayer.ClientLevel$ClientLevelData": ["getDifficulty();", "isHardcore();"],
    "net.minecraft.world.level.Level": ["dimension();"],
    "net.minecraft.resources.ResourceKey": ["identifier();"],
    "net.minecraft.util.thread.BlockableEventLoop": ["java.util.concurrent.Executor"],
}
with tempfile.TemporaryDirectory() as tmp:
    jar = Path(tmp) / "client.jar"
    jar.write_bytes(data)
    for cls, members in checks.items():
        listing = subprocess.check_output(["javap", "-p", "-classpath", str(jar), cls], text=True)
        for member in members:
            assert member in listing, (cls, member)
print("MINECRAFT 26.3 SIGNATURES PASS")
