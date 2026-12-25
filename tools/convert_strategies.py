#!/usr/bin/env python3
"""Convert Flowseal 2.0.0 .bat strategies into Aeroway strategies.json."""

from __future__ import annotations

import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BAT_DIR = ROOT / "packaging" / "zapret"
OUT = ROOT / "packaging" / "strategies.json"

DESCRIPTIONS: dict[str, tuple[str, str, list[str], bool]] = {
    "general": (
        "general",
        "Базовая стратегия Flowseal: multisplit для TLS и fake для QUIC.",
        ["flowseal", "базовая"],
        True,
    ),
    "general-alt": (
        "general (ALT)",
        "Вариант ALT: fakedsplit и дополнительные fake TLS.",
        ["flowseal", "alt"],
        False,
    ),
    "general-alt2": (
        "general (ALT2)",
        "Вариант ALT2: multisplit с pos=2 и seqovl=652.",
        ["flowseal", "alt"],
        False,
    ),
    "general-alt3": (
        "general (ALT3)",
        "Вариант ALT3: hostfakesplit и fake_default_tls.",
        ["flowseal", "alt"],
        False,
    ),
    "general-alt4": (
        "general (ALT4)",
        "Вариант ALT4: blob zero4 и подмена tcp_seq/tcp_ack.",
        ["flowseal", "alt"],
        False,
    ),
    "general-alt5": (
        "general (ALT5)",
        "Вариант ALT5: объединённый Domain TLS. Flowseal помечает его как нерекомендуемый.",
        ["flowseal", "alt", "не рекомендуется"],
        False,
    ),
    "general-alt6": (
        "general (ALT6)",
        "Вариант ALT6: как general, но seqovl=681 во всех TLS-профилях.",
        ["flowseal", "alt"],
        False,
    ),
    "general-alt7": (
        "general (ALT7)",
        "Вариант ALT7: quic-upgrade.lua и syndata на IP TLS.",
        ["flowseal", "alt"],
        False,
    ),
    "general-alt8": (
        "general (ALT8)",
        "Вариант ALT8: fake_default_tls с tcp_seq=2.",
        ["flowseal", "alt"],
        False,
    ),
    "general-alt9": (
        "general (ALT9)",
        "Вариант ALT9: отдельный профиль Googlevideo и hostfakesplit.",
        ["flowseal", "alt"],
        False,
    ),
    "general-alt10": (
        "general (ALT10)",
        "Вариант ALT10: fake stun/tls_4pda/tls_sferum и tcp_ts=-600000.",
        ["flowseal", "alt"],
        False,
    ),
    "general-alt11": (
        "general (ALT11)",
        "Вариант ALT11 Flowseal: zero4, расширенный Youtube multidisorder.",
        ["flowseal", "alt"],
        False,
    ),
    "general-alt12": (
        "general (ALT12)",
        "Вариант ALT12: hostfakesplit для Youtube и раздельные Discord payload.",
        ["flowseal", "alt"],
        False,
    ),
    "general-alt13": (
        "general (ALT13)",
        "Вариант ALT13: quic-upgrade, профиль Googlevideo и tls_sochi_park.",
        ["flowseal", "alt"],
        False,
    ),
    "general-alt14": (
        "general (ALT14)",
        "Вариант ALT14: упор на multidisorder и blob zero4.",
        ["flowseal", "alt"],
        False,
    ),
    "general-exp": (
        "general (EXP)",
        "Экспериментальная стратегия Flowseal: filter-l7=quic и zero256.",
        ["flowseal", "эксперимент"],
        False,
    ),
    "general-fake-tls-auto": (
        "general (FAKE TLS AUTO)",
        "Автоподбор fake TLS вместе с multidisorder.",
        ["flowseal", "fake-tls"],
        True,
    ),
    "general-fake-tls-auto-alt": (
        "general (FAKE TLS AUTO ALT)",
        "FAKE TLS AUTO с fakedsplit.",
        ["flowseal", "fake-tls"],
        False,
    ),
    "general-fake-tls-auto-alt2": (
        "general (FAKE TLS AUTO ALT2)",
        "FAKE TLS AUTO с fake_default_tls и tcp_seq=10000000.",
        ["flowseal", "fake-tls"],
        False,
    ),
    "general-fake-tls-auto-alt3": (
        "general (FAKE TLS AUTO ALT3)",
        "FAKE TLS AUTO с quic_rutube, quic-upgrade и zero4.",
        ["flowseal", "fake-tls"],
        False,
    ),
    "general-fake-tls-auto-alt4": (
        "general (FAKE TLS AUTO ALT4)",
        "Как FAKE TLS AUTO ALT3, с другими позициями multidisorder.",
        ["flowseal", "fake-tls"],
        False,
    ),
    "general-simple-fake": (
        "general (SIMPLE FAKE)",
        "Упрощённые fake-пакеты и hostfakesplit для Youtube.",
        ["flowseal", "simple-fake"],
        True,
    ),
    "general-simple-fake-alt": (
        "general (SIMPLE FAKE ALT)",
        "SIMPLE FAKE с tcp_seq=2 у fake TLS.",
        ["flowseal", "simple-fake"],
        False,
    ),
    "general-simple-fake-alt2": (
        "general (SIMPLE FAKE ALT2)",
        "SIMPLE FAKE с tcp_ts=-600000.",
        ["flowseal", "simple-fake"],
        False,
    ),
}


def bat_id(name: str) -> str:
    stem = Path(name).stem
    if stem == "general":
        return "general"
    inner = stem[len("general (") : -1] if stem.startswith("general (") else stem
    slug = inner.lower().replace(" ", "-")
    return f"general-{slug}"


def tokenize(text: str) -> list[str]:
    tokens: list[str] = []
    buf: list[str] = []
    quote: str | None = None
    i = 0
    while i < len(text):
        ch = text[i]
        if quote:
            if ch == quote:
                quote = None
            else:
                buf.append(ch)
            i += 1
            continue
        if ch in "\"'":
            quote = ch
            i += 1
            continue
        if ch.isspace():
            if buf:
                tokens.append("".join(buf))
                buf = []
            i += 1
            continue
        buf.append(ch)
        i += 1
    if buf:
        tokens.append("".join(buf))
    return tokens


def extract_args(bat_text: str) -> list[str]:
    lines = bat_text.splitlines()
    capture = False
    continued = False
    chunks: list[str] = []
    for raw in lines:
        line = raw.rstrip()
        if not capture:
            lower = line.lower()
            idx = lower.find("winws2.exe")
            if idx < 0:
                continue
            capture = True
            line = line[idx + len("winws2.exe") :]
            if line.startswith('"'):
                line = line[1:]
        stripped = line.strip()
        if not stripped:
            if continued:
                continue
            if chunks:
                break
            continue
        continued = stripped.endswith("^")
        if continued:
            stripped = stripped[:-1].rstrip()
        chunks.append(stripped)
        if not continued:
            break
    blob = " ".join(chunks)
    blob = blob.replace("%BIN%", "{bin}")
    blob = blob.replace("%LISTS%", "{lists}")
    blob = blob.replace("%LUA%", "{lua}")
    blob = blob.replace("%GameFilterTCP%", "{game_filter_tcp}")
    blob = blob.replace("%GameFilterUDP%", "{game_filter_udp}")
    blob = blob.replace("%GameFilter%", "{game_filter}")
    blob = blob.replace("%YoutubeWSOptions%", " {youtube_ws_options} ")
    blob = blob.replace("%YoutubeWSProfile%", " {youtube_ws_profile} ")
    tokens = tokenize(blob)
    cleaned: list[str] = []
    for tok in tokens:
        if tok in {"^", ""}:
            continue
        tok = tok.replace("{bin}", "{bin}/")
        tok = tok.replace("{lists}", "{lists}/")
        tok = tok.replace("{lua}", "{lua}/")
        tok = tok.replace("//", "/")
        cleaned.append(tok)
    return cleaned


NIKO_ARGS = [
    "--wf-tcp-out=80,443,2053,2083,2087,2096,8443,{game_filter_tcp}",
    "--wf-udp-out=443,19294-19344,50000-50100,{game_filter_udp}",
    "{youtube_ws_options}",
    "--lua-init=@{lua}/blobs.lua",
    "--lua-init=@{lua}/zapret-lib.lua",
    "--lua-init=@{lua}/zapret-antidpi.lua",
    "--template=i",
    "--ipset-exclude={lists}/ipset-exclude.txt",
    "--ipset-exclude={lists}/ipset-exclude-user.txt",
    "--new",
    "--template=h",
    "--hostlist-exclude={lists}/list-exclude.txt",
    "--hostlist-exclude={lists}/list-exclude-user.txt",
    "--import=i",
    "--new",
    "{youtube_ws_profile}",
    "--name=Domain Quic",
    "--filter-udp=443",
    "--hostlist={lists}/list-general.txt",
    "--hostlist={lists}/list-general-user.txt",
    "--import=h",
    "--payload=quic_initial",
    "--lua-desync=fake:blob=quic_google:repeats=11",
    "--new",
    "--name=Discord Voice",
    "--filter-udp=19294-19344,50000-50100",
    "--filter-l7=discord,stun",
    "--payload=discord_ip_discovery,stun",
    "--lua-desync=fake:blob=ACTIVE_DISCORD:repeats=6",
    "--new",
    "--name=Discord Media",
    "--filter-tcp=2053,2083,2087,2096,8443",
    "--hostlist-domains=discord.media",
    "--payload=tls_client_hello",
    "--lua-desync=fake:blob=tls_google:tcp_ts=-1000:repeats=8",
    "--lua-desync=multisplit:pos=1:seqovl=681:seqovl_pattern=tls_google",
    "--new",
    "--name=Youtube",
    "--filter-tcp=443",
    "--hostlist={lists}/list-google.txt",
    "--payload=tls_client_hello",
    "--lua-desync=fake:blob=tls_google:tcp_ts=-1000:repeats=8:ip_id=zero",
    "--lua-desync=multisplit:pos=1:seqovl=681:seqovl_pattern=tls_google:ip_id=zero",
    "--new",
    "--name=Domain TLS",
    "--filter-tcp=80,443",
    "--hostlist={lists}/list-general.txt",
    "--hostlist={lists}/list-general-user.txt",
    "--import=h",
    "--payload=tls_client_hello",
    "--lua-desync=fake:blob=stun:tcp_ts=-1000:repeats=8",
    "--lua-desync=fake:blob=tls_onetrust:tcp_ts=-1000:repeats=8",
    "--lua-desync=multisplit:pos=1:seqovl=664:seqovl_pattern=tls_onetrust",
    "--payload=http_req",
    "--lua-desync=fake:blob=tls_onetrust:tcp_ts=-1000:repeats=8",
    "--lua-desync=multisplit:pos=1:seqovl=664:seqovl_pattern=tls_onetrust",
    "--new",
    "--name=IP Quic",
    "--filter-udp=443",
    "--ipset={lists}/ipset-all.txt",
    "--import=h",
    "--payload=quic_initial",
    "--lua-desync=fake:blob=quic_google:repeats=11",
    "--new",
    "--name=IP TLS",
    "--filter-tcp=80,443,8443",
    "--ipset={lists}/ipset-all.txt",
    "--import=h",
    "--payload=tls_client_hello",
    "--lua-desync=fake:blob=stun:tcp_ts=-1000:repeats=8",
    "--lua-desync=fake:blob=tls_onetrust:tcp_ts=-1000:repeats=8",
    "--lua-desync=multisplit:pos=1:seqovl=664:seqovl_pattern=tls_onetrust",
    "--payload=http_req",
    "--lua-desync=fake:blob=tls_onetrust:tcp_ts=-1000:repeats=8",
    "--lua-desync=multisplit:pos=1:seqovl=664:seqovl_pattern=tls_onetrust",
    "--new",
    "--name=GameFilter TCP",
    "--filter-tcp={game_filter_tcp}",
    "--ipset={lists}/ipset-all.txt",
    "--import=i",
    "--out-range=-n4",
    "--payload=all",
    "--lua-desync=fake:blob=stun:tcp_ts=-1000:repeats=8:payload=all",
    "--lua-desync=fake:blob=tls_onetrust:tcp_ts=-1000:repeats=8:payload=all",
    "--lua-desync=multisplit:pos=1:seqovl=664:seqovl_pattern=tls_onetrust:payload=all",
    "--new",
    "--name=GameFilter UDP",
    "--filter-udp={game_filter_udp}",
    "--ipset={lists}/ipset-all.txt",
    "--import=i",
    "--out-range=-n4",
    "--payload=all",
    "--lua-desync=fake:blob=stun:repeats=10:payload=all",
]


def main() -> None:
    strategies: list[dict] = []
    bats = sorted(
        [p for p in BAT_DIR.glob("general*.bat")],
        key=lambda p: p.name.lower(),
    )
    for bat in bats:
        sid = bat_id(bat.name)
        name, description, tags, recommended = DESCRIPTIONS[sid]
        args = extract_args(bat.read_text(encoding="utf-8", errors="replace"))
        if not args:
            raise SystemExit(f"no args in {bat}")
        if any("winws.exe" in a.lower() for a in args):
            raise SystemExit(f"legacy winws in {bat}")
        strategies.append(
            {
                "id": sid,
                "name": name,
                "description": description,
                "tags": tags,
                "recommended": recommended,
                "personal": False,
                "engine": "winws2",
                "source": "Flowseal 2.0.0",
                "args": args,
            }
        )

    strategies.append(
        {
            "id": "niko-alt11",
            "name": "Niko_ALT11",
            "description": "Личная авторская стратегия Niko, переписанная с winws на актуальный синтаксис winws2.",
            "tags": ["личная", "авторская", "niko"],
            "recommended": True,
            "personal": True,
            "engine": "winws2",
            "source": "Niko",
            "args": NIKO_ARGS,
        }
    )

    payload = {
        "version": "2.0.0",
        "engine": "winws2",
        "flowseal": "2.0.0",
        "strategies": strategies,
    }
    OUT.write_text(json.dumps(payload, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"wrote {OUT} ({len(strategies)} strategies)")
    for item in strategies:
        print(f"  {item['id']}: {len(item['args'])} args")


if __name__ == "__main__":
    main()
