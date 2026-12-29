"""pair.py PROBE [--check | --keep DIR]: reads the Goodix 27c6:55b4 with the driver's own
read-only probe and, without --check, writes the all-zero key the driver needs. Run by setup.sh.

Only the key is written, never the firmware, and only when the reader is in the state where the
driver's authors tested it (firmware 10041) or where two owners reported it working without flashing
(10042: issue 24 and pull request 6 of the driver). Anything else stops here.
"""
import importlib.util
import json
import os
import struct
import sys

WRITE_KEY = 0xE0
FIRMWARE = "GF3268_RTSEC_APP_10041"
# The same firmware gives either name.
REPORTED = ("GF3208_RTSEC_APP_10042", "GF3268_RTSEC_APP_10042")
# The two writes of tools/capture_dataset_55b4.py (--write-zero-psk): a marker in place of the
# copy sealed by Windows, then the all-zero key as the reader stores it.
MARKER = (0xBB010002, b"AAAABBBBCCCCDD")
ZERO_KEY = (0xBB010003, bytes.fromhex(
    "ec35ae3abb45ed3f12c4751f1e5c2cc05b3c5452e9104d9f2a3118644f37a04b"
    "6fd66b1d97cf80f1345f76c84f03ff30bb51bf308f2a9875c41e6592cd2a2f9e"
    "60809b17b5316037b69bb2fa5d4c8ac31edb3394046ec06bbdacc57da6a756c5"))


def load(path):
    spec = importlib.util.spec_from_file_location("probe_55x4", path)
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m


def state(m, r):
    """What to do with this reader: "ready", "pair" or the reason not to touch it."""
    if r["errors"]:
        return "o leitor não respondeu a tudo: %s" % r["errors"]
    if not r["firmware"].startswith(m.FIRMWARE_PREFIXES):
        return "o driver não aceita o firmware %s" % r["firmware"]
    if int(r["chip_id"], 16) & m.CHIP_FAMILY_MASK != m.CHIP_FAMILY:
        return "o chip %s não é o que o driver conhece" % r["chip_id"]
    if r["psk_hash"] is None:
        return "não deu para ler a chave atual"
    if bytes.fromhex(r["psk_hash"]) == m.ZERO_PSK_HASH:
        return "ready"
    if r["iap"] != m.EXPECTED_IAP:
        return "o programa de partida %s não é o %s" % (r["iap"], m.EXPECTED_IAP)
    if r["firmware"] not in (FIRMWARE, *REPORTED):
        return ("o firmware é o %s, e a gravação da chave só é conhecida no 10041 e no 10042"
                % r["firmware"])
    return "pair"


def write(m, p, tlv, data):
    """One write of the key area, through the probe's framing (which itself refuses writes)."""
    allowed = m.READ_ONLY_COMMANDS
    m.READ_ONLY_COMMANDS = allowed | {WRITE_KEY}
    try:
        reply = p.send(WRITE_KEY, struct.pack("<II", tlv, len(data)) + data)
    finally:
        m.READ_ONLY_COMMANDS = allowed
    if not reply or reply[0] != 0:
        raise m.ProtocolError("o leitor recusou a gravação: %s" % reply.hex())


def pair(m, p, keep, r):
    os.makedirs(keep, mode=0o700, exist_ok=True)
    path = os.path.join(keep, "before.json")
    if not os.path.exists(path):
        ok, _, sealed = p.psk_read(m.TLV_PSK_BLOB)
        with open(path, "w", opener=lambda f, g: os.open(f, g, 0o600)) as f:
            json.dump(dict(r, sealed_key=sealed.hex() if ok else None), f, indent=1)
    print("O estado de antes ficou em", path)
    for tlv, data in (MARKER, ZERO_KEY):
        write(m, p, tlv, data)
    ok, _, now = p.psk_read(m.TLV_PSK_HASH, 32)
    if not ok or now != m.ZERO_PSK_HASH:
        raise m.ProtocolError("a chave lida depois não é a gravada: %s" % now.hex())


def main(argv, transport=None, answer=input):
    m = load(argv[0])
    t = transport or m.UsbTransport()
    try:
        p = m.Probe(t)
        r = m.run(p)
        for k in ("firmware", "iap", "chip_id", "psk_hash"):
            print("%-9s %s" % (k, r.get(k)))
        s = state(m, r)
        if s == "ready":
            print("PRONTO: o leitor já tem a chave que o driver usa.")
            return 0
        if s != "pair":
            print("PARE:", s + ".\nNada foi gravado no leitor.")
            return 1
        if "--check" in argv:
            print("FALTA A CHAVE: o firmware é o certo, só falta o comando pair. Nada foi gravado.")
            return 0
        print("\nVou gravar a chave do driver no leitor. O firmware não é tocado.\n"
              "A chave antiga, do Windows, deixa de valer, e não há comando para devolvê-la.")
        if r["firmware"] in REPORTED:
            print("No firmware 10042, os autores não testaram; dois donos contaram que funcionou.")
        if answer("Para gravar, escreva GRAVAR: ").strip() != "GRAVAR":
            print("Nada foi gravado.")
            return 0
        try:
            pair(m, p, argv[argv.index("--keep") + 1], r)
        except (m.ProtocolError, TimeoutError) as e:
            print("NÃO DEU CERTO:", e, "\nNão repita. Rode o check e guarde o que ele disser.")
            return 1
        print("PRONTO: a chave foi gravada e conferida. Cadastre o dedo em Preferências > Segurança.")
        return 0
    finally:
        if hasattr(t, "close"):
            t.close()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
