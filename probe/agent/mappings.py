"""Generate the small runtime lookup table from Mojang's version metadata."""
import concurrent.futures
import hashlib
import json
import re
import urllib.request
from pathlib import Path

M = "net.minecraft.client.Minecraft"
G = "net.minecraft.client.multiplayer.MultiPlayerGameMode"
L = "net.minecraft.client.multiplayer.ClientLevel"
D = L + "$ClientLevelData"
KEY = "net.minecraft.resources.ResourceKey"
SPECS = [
    (M, "getInstance()"), (M, "level"), (M, "player"), (M, "gameMode"),
    (M, "hasSingleplayerServer()"), (G, "getPlayerMode()"),
    (L, "getLevelData()"), (D, "getDifficulty()"), (D, "isHardcore()"),
    ("net.minecraft.world.level.Level", "dimension()"), (KEY, "location()")
]

def download(url, sha=None):
    with urllib.request.urlopen(url, timeout=90) as response:
        data = response.read()
    if sha and hashlib.sha1(data).hexdigest() != sha:
        raise ValueError("SHA-1 mismatch")
    return data

def parse(raw):
    owner = None
    values = {}
    for line in raw.splitlines():
        if line.startswith("#"):
            continue
        if not line.startswith(" ") and line.endswith(":"):
            owner, name = line[:-1].split(" -> ")
            if owner == M:
                values["class"] = name
        elif " -> " in line:
            left, right = line.strip().split(" -> ")
            left = re.sub(r"^\d+:\d+:", "", left)
            member = re.sub(r":\d+(?::\d+)?$", "", left.split(" ", 1)[-1])
            if (owner, member) in SPECS:
                values[(owner, member)] = right
    return [values["class"]] + [values.get(k, "-") for k in SPECS]

def version(entry):
    meta = json.loads(download(entry["url"], entry.get("sha1")))
    artifact = meta["downloads"]["client_mappings"]
    cols = parse(download(artifact["url"], artifact["sha1"]).decode())
    if "-" in cols[:6]:
        raise ValueError("Required members missing for " + entry["id"])
    return entry["id"] + "=" + ",".join(cols)

if __name__ == "__main__":
    manifest = json.loads(download("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json"))
    releases = [v for v in manifest["versions"] if v["type"] == "release" and re.fullmatch(r"1\.(20|21)(\.\d+)?", v["id"])]
    with concurrent.futures.ThreadPoolExecutor(max_workers=5) as pool:
        rows = list(pool.map(version, releases))
    assert len(rows) >= 10
    Path("classes/mappings.properties").write_text("\n".join(sorted(rows)) + "\n", encoding="ascii")
    print("Mojang mapping versions:", len(rows))
