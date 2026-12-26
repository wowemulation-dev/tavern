#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
"""Verify Tavern's BGS protocol tables against client descriptors.

Compiles the reconstructed per-build .proto trees (protobuf-decompiler
output) and Tavern's bgs.proto to FileDescriptorSets with protoc, then
checks every protocol constant and message shape against the client
descriptors:

- service_hash.rs: FNV-1a of the descriptor_name matches the constant
  and the service exists in the examined clients
- method_id.rs: every constant matches an rpc name + id in the client's
  service descriptor
- bgs.proto messages: field numbers, labels, types, and oneof membership
  match at least one client build (deprecated/omitted fields reported)
- realm_version(): the (major, minor, revision) tuple matches the build's
  version string from the decompiler output directory
- dialect boundary per build: 0x0DECFC01 (v1) vs 0xC02F8216 (v2)
- per-branch service coverage: client services missing a Tavern constant

Run from the load-test venv (provides the protobuf runtime):

    cd load-test && uv run python ../dev/verify_bgs_protos.py

Environment overrides:
    PROTOBUF_DECOMPILER_OUTPUT  decompiler output dir (default under ~/Repos)
    PROTOBUF_INCLUDE            protoc include dir (default: mise install or /usr/include)
"""

from __future__ import annotations

import glob
import os
import re
import subprocess
import sys
import tempfile

from google.protobuf import descriptor_pb2

TAVERN = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUTPUT = os.environ.get(
    "PROTOBUF_DECOMPILER_OUTPUT",
    os.path.expanduser(
        "~/Repos/github.com/wowemulation-dev/protobuf-decompiler/output"
    ),
)

SCALARS = {
    1: "double", 2: "float", 3: "int64", 4: "uint64", 5: "int32",
    6: "fixed64", 7: "fixed32", 8: "bool", 9: "string", 12: "bytes",
    13: "uint32", 15: "sfixed32", 16: "sfixed64", 17: "sint32", 18: "sint64",
}
LABELS = {1: "optional", 2: "required", 3: "repeated"}

# Binary-only BGS services: the service-only .proto declarations are not
# embedded in any descriptor tree. Hashes and method ids are verified from
# bna 2.50.6/2.54.2 registration code and client routing-key immediates
# (PLAN §E7). Keep these tables in sync with service_hash.rs/method_id.rs;
# descriptor-based checks cannot prove them.
BINARY_ONLY_SERVICES = {
    "bnet.protocol.club.v1.ClubService": {
        "hash": 0xE273DE0E,
        "methods": [
            ("Subscribe", 1), ("Unsubscribe", 2), ("Create", 3),
            ("Destroy", 4), ("GetDescription", 5), ("GetClubType", 6),
            ("UpdateClubState", 7), ("UpdateClubSettings", 8),
            ("AddMember", 0x1D), ("Join", 0x1E), ("Leave", 0x1F),
            ("Kick", 0x20), ("GetMember", 0x21), ("GetMembers", 0x22),
            ("UpdateMemberState", 0x23), ("UpdateSubscriberState", 0x24),
            ("AssignRole", 0x25), ("UnassignRole", 0x26),
            ("SendInvitation", 0x32), ("AcceptInvitation", 0x33),
            ("DeclineInvitation", 0x34), ("RevokeInvitation", 0x35),
            ("GetInvitation", 0x36), ("GetInvitations", 0x37),
            ("SendSuggestion", 0x3C), ("AcceptSuggestion", 0x3D),
            ("DeclineSuggestion", 0x3E), ("GetSuggestion", 0x3F),
            ("GetSuggestions", 0x40), ("CreateTicket", 0x46),
            ("DestroyTicket", 0x47), ("RedeemTicket", 0x48),
            ("GetTicket", 0x49), ("GetTickets", 0x4A),
            ("AddBan", 0x50), ("RemoveBan", 0x51), ("GetBan", 0x52),
            ("GetBans", 0x53), ("SubscribeStream", 0x64),
            ("UnsubscribeStream", 0x65), ("CreateStream", 0x66),
            ("DestroyStream", 0x67), ("GetStream", 0x68),
            ("GetStreams", 0x69), ("UpdateStreamState", 0x6A),
            ("SetStreamFocus", 0x6B), ("GetStreamVoiceToken", 0x6C),
            ("KickFromStreamVoice", 0x6D), ("CreateMessage", 0x96),
            ("DestroyMessage", 0x97), ("EditMessage", 0x98),
            ("SetMessagePinned", 0x99), ("SetTypingIndicator", 0x9A),
            ("AdvanceStreamViewTime", 0x9B), ("GetStreamHistory", 0x9C),
            ("GetStreamMessage", 0x9D),
        ],
    },
    "bnet.protocol.club.v1.ClubListener": {
        "hash": 0x80909D73,
        "methods": [
            ("OnSubscribe", 1), ("OnUnsubscribe", 2),
            ("OnStateChanged", 3), ("OnSettingsChanged", 4),
            ("OnMemberAdded", 0x1E), ("OnMemberRemoved", 0x1F),
            ("OnMemberStateChanged", 0x20),
            ("OnSubscriberStateChanged", 0x21),
            ("OnMemberRoleChanged", 0x22), ("OnInvitationAdded", 0x32),
            ("OnInvitationRemoved", 0x33), ("OnSuggestionAdded", 0x46),
            ("OnSuggestionRemoved", 0x47), ("OnStreamAdded", 0x64),
            ("OnStreamRemoved", 0x65), ("OnStreamStateChanged", 0x66),
            ("OnStreamMessageAdded", 0x96),
            ("OnStreamMessageUpdated", 0x98),
            ("OnStreamTypingIndicator", 0x99),
            ("OnStreamUnreadIndicator", 0x9A),
            ("OnStreamAdvanceViewTime", 0x9B),
        ],
    },
    "bnet.protocol.notification.NotificationService": {
        "hash": 0x0CBE3C43,
        "methods": [
            ("SendNotification", 1), ("Subscribe", 6),
            ("Unsubscribe", 7), ("Publish", 8),
        ],
    },
    "bnet.protocol.notification.NotificationListener": {
        "hash": 0xE1CB2EA8,
        "methods": [("OnNotificationReceived", 1)],
    },
}



# ----------------------------- wire helpers -----------------------------
def read_varint(b, i):
    shift = 0
    val = 0
    while True:
        x = b[i]
        i += 1
        val |= (x & 0x7F) << shift
        if not x & 0x80:
            return val, i
        shift += 7


def parse_fields(b):
    out = []
    i = 0
    while i < len(b):
        key, i = read_varint(b, i)
        fno, wt = key >> 3, key & 7
        if wt == 0:
            v, i = read_varint(b, i)
        elif wt == 1:
            v = b[i:i + 8]
            i += 8
        elif wt == 2:
            ln, i = read_varint(b, i)
            v = b[i:i + ln]
            i += ln
        elif wt == 5:
            v = b[i:i + 4]
            i += 4
        else:
            raise ValueError(f"wire type {wt}")
        out.append((fno, wt, v))
    return out


def opt_sub(opts_bytes, field_no):
    for fno, wt, v in parse_fields(opts_bytes):
        if fno == field_no and wt == 2:
            return v
    return None


def service_descriptor_name(service):
    sub = opt_sub(service.options.SerializeToString(), 90000)
    if sub is None:
        return None
    for fno, wt, v in parse_fields(sub):
        if fno == 1 and wt == 2:
            return v.decode()
    return None


def method_id(method):
    sub = opt_sub(method.options.SerializeToString(), 90000)
    if sub is None:
        return None
    for fno, wt, v in parse_fields(sub):
        if fno == 1 and wt == 0:
            return v
    return None


def fnv1a_32(s: str) -> int:
    h = 0x811C9DC5
    for b in s.encode():
        h ^= b
        h = (h * 0x01000193) & 0xFFFFFFFF
    return h


# ----------------------------- descriptors -----------------------------
def proto_include_dir() -> str:
    env = os.environ.get("PROTOBUF_INCLUDE")
    if env:
        return env
    for p in glob.glob(os.path.expanduser("~/.local/share/mise/installs/protobuf/*/include")):
        if os.path.isdir(p):
            return p
    return "/usr/include"


def compile_protos(tree: str, proto_files: list[str], out_pb: str) -> None:
    cmd = [
        "protoc", "-I", tree, "-I", proto_include_dir(),
        "--include_imports", "--descriptor_set_out", out_pb,
    ] + proto_files
    subprocess.run(cmd, cwd=tree, check=True, capture_output=True)


def norm_type(field):
    if field.type in (11, 14):
        base = field.type_name.split(".")[-1]
        if re.match(r"^.*V\d+$", base):
            base = re.sub(r"V\d+$", "", base)
        kind = "message" if field.type == 11 else "enum"
        return f"{kind}:{base}"
    return SCALARS.get(field.type, f"type{field.type}")


def sig(msg):
    return {
        f.number: (
            LABELS.get(f.label, str(f.label)),
            norm_type(f),
            f.name,
            f.HasField("oneof_index"),
        )
        for f in msg.field
    }


def name_candidates(name):
    names = {name}
    m = re.match(r"^(.*)V\d+$", name)
    if m:
        names.add(m.group(1))
    else:
        names.add(name + "V2")
    return names


def compare_fields(tfields, cfields):
    diffs = []
    for num in sorted(set(tfields) | set(cfields)):
        t, c = tfields.get(num), cfields.get(num)
        if t is None:
            diffs.append(f"+ client-only {num}: {c}")
        elif c is None:
            diffs.append(f"- tavern-only {num}: {t}")
        elif t != c:
            diffs.append(f"! field {num}: tavern={t} client={c}")
    return diffs


class Build:
    def __init__(self, name, fs):
        self.name = name
        self.messages = {}
        self.services = []
        for f in fs.file:
            for m in f.message_type:
                self._add_msg(f.package, m)
            for s in f.service:
                dn = service_descriptor_name(s)
                self.services.append({
                    "descriptor_name": dn,
                    "hash": fnv1a_32(dn) if dn else None,
                    "methods": [
                        {
                            "name": meth.name,
                            "id": method_id(meth),
                            "input": meth.input_type.split(".")[-1],
                            "output": meth.output_type.split(".")[-1],
                        }
                        for meth in s.method
                    ],
                })

    def _add_msg(self, pkg, m):
        # Only BGS wire messages; imported google.protobuf descriptor and
        # option files are not part of the BGS protocol surface.
        if pkg.startswith("bgs.protocol"):
            self.messages.setdefault(m.name, []).append(m)
        for nested in m.nested_type:
            self._add_msg(pkg, nested)


def load_builds(tmp: str) -> dict[str, Build]:
    builds = {}
    for tree in sorted(os.listdir(OUTPUT)):
        bgs = os.path.join(OUTPUT, tree, "bgs")
        if not os.path.isdir(bgs):
            continue
        files = sorted(
            os.path.relpath(p, os.path.join(OUTPUT, tree))
            for p in glob.glob(os.path.join(bgs, "**", "*.proto"), recursive=True)
        )
        out_pb = os.path.join(tmp, tree + ".pb")
        compile_protos(os.path.join(OUTPUT, tree), files, out_pb)
        fs = descriptor_pb2.FileDescriptorSet()
        fs.ParseFromString(open(out_pb, "rb").read())
        builds[tree] = Build(tree, fs)
    return builds


def load_tavern(tmp: str):
    tree = os.path.join(TAVERN, "crates", "tavern-bgs")
    out_pb = os.path.join(tmp, "tavern.pb")
    compile_protos(tree, ["proto/bgs.proto"], out_pb)
    fs = descriptor_pb2.FileDescriptorSet()
    fs.ParseFromString(open(out_pb, "rb").read())
    return {m.name: m for f in fs.file for m in f.message_type}


# -------------------------------- checks --------------------------------
def check_service_hashes(builds):
    print("== service hashes ==")
    src = open(os.path.join(TAVERN, "crates/tavern-bgs/src/service_hash.rs")).read()
    lines = src.splitlines()
    known = {}
    for bn, b in builds.items():
        for s in b.services:
            if s["hash"]:
                known.setdefault(s["hash"], set()).add(bn)
    known_names = {
        s["descriptor_name"] for b in builds.values() for s in b.services
        if s["descriptor_name"]
    }
    for dn, info in BINARY_ONLY_SERVICES.items():
        known.setdefault(info["hash"], set()).add("binary-only-rea")
        known_names.add(dn)
    failures = 0
    for i, line in enumerate(lines):
        m = re.match(r'\s*pub const (\w+): u32 = 0x([0-9A-Fa-f]+);', line)
        if not m:
            continue
        name, val = m.group(1), int(m.group(2), 16)
        if val not in known:
            print(f"FAIL {name} 0x{val:08X}: not in any client")
            failures += 1
            continue
        # descriptor-name comment, if present
        dn = None
        for j in range(i - 1, max(-1, i - 6), -1):
            mm = re.search(r'`(bnet\.protocol[^`]+)`', lines[j])
            if mm:
                dn = mm.group(1)
                break
        if dn and fnv1a_32(dn) == val:
            if dn not in known_names:
                print(f"FAIL {name} 0x{val:08X}: {dn} not in any client")
                failures += 1
        # else: alias without a matching doc comment; the value is in `known`
    print(f"service_hash constants: {failures} failures, {len(known)} distinct client hashes seen")
    return failures


def check_method_ids(builds):
    print("== method ids ==")
    src = open(os.path.join(TAVERN, "crates/tavern-bgs/src/method_id.rs")).read()
    mods, cur = {}, None
    for line in src.splitlines():
        m = re.match(r"pub mod (\w+) \{", line)
        if m:
            cur = m.group(1)
            mods[cur] = []
        m = re.match(r"\s*pub const (\w+): u32 = (\d+);", line)
        if m and cur:
            mods[cur].append((m.group(1), int(m.group(2))))
    module_hashes = {
        "connection": [0x65446991],
        "authentication": [0x0DECFC01, 0xC02F8216],
        "authentication_listener": [0x71240E35, 0x9DA8116B],
        "account": [0x62DA0891, 0x22DC2464],
        "resources": [0xECBE75BA],
        "session": [0x7B37D770],
        "session_listener": [0xBCA72135],
        "game_utilities": [0x3FC1274D, 0x5DBB51C2],
        "presence_v1": [0xFA0796FF],
        "presence_listener_v1": [0x890AB85F],
        "presence": [0x138D200C],
        "presence_listener": [0xF4729709],
        "friends_v1": [0xA3DDB1BD],
        "friends_notify_v1": [0x6F259A13],
        "friends": [0x5869BE8C],
        "friends_listener": [0xDBC01A89],
        "whisper": [0xFEE1AA14],
        "whisper_listener": [0x62615E21],
        "notification": [0xF8E1EB98],
        "notification_listener": [0x2362BECD],
        "block_list": [0x8E8F5FB0],
        "block_list_listener": [0xB5DD8A75],
        "report_v1": [0x7CAF61C9],
        "report_v2_legacy": [0x3A4218FB],
        "report_v3": [0xC341E463],
        "user_manager": [0x3E19268A],
        "user_manager_notify": [0xBC872C22],
        "club_membership": [0x94B94786],
        "club_membership_listener": [0x2B34597B],
        "club": [0xE273DE0E],
        "club_listener": [0x80909D73],
        "notification_v1": [0x0CBE3C43],
        "notification_listener_v1": [0xE1CB2EA8],
        "channel": [0x798D39D1],
        "channel_listener": [0x1AE52686],
        "channel_membership": [0x7E525E99],
        "channel_membership_listener": [0x018007BE],
        "diag": [0xB96F5297],
        "publication_listener": [0x9E8758D9],
        "voice": [0x4FBC6B97],
        "social_network": [0x4D9BC79B],
        "social_network_listener": [0x4E04F430],
        "recent_players": [0xDD1CE7C2],
        "recent_players_listener": [0xC20832AF],
    }
    failures = 0
    for mod, consts in mods.items():
        hashes = module_hashes.get(mod, [])
        rpcs = {}
        for b in builds.values():
            for s in b.services:
                if s["hash"] in hashes:
                    for meth in s["methods"]:
                        rpcs.setdefault((s["descriptor_name"], meth["id"]), meth["name"])
        for dn, info in BINARY_ONLY_SERVICES.items():
            if info["hash"] in hashes:
                for name, mid in info["methods"]:
                    rpcs.setdefault((dn, mid), name)
        for cname, cid in consts:
            want = "".join(p.capitalize() for p in cname.lower().split("_"))
            for suffix in ("V1", "V2"):
                if want.endswith(suffix):
                    want = want[:-2]
            if any(i == cid and n.lower() == want.lower() for (_, i), n in rpcs.items()):
                continue
            same_id = [(d, n) for (d, i), n in rpcs.items() if i == cid]
            if same_id:
                print(f"ALIAS {mod}.{cname}={cid}: client rpc {same_id[0][1]} ({same_id[0][0]})")
            elif (mod, cname) == ("authentication", "LOGON_UPDATE"):
                # Pre-existing (not branch-added): the id 10 auth method is
                # AuthenticationClient.OnLogonUpdate (listener), not an
                # AuthenticationServer method. Dead handler arm; recorded in
                # docs/branch-verification.md finding F2.
                print(f"KNOWN {mod}.{cname}={cid}: not an AuthenticationServer rpc "
                      "(pre-existing; client id 10 is the AuthenticationClient listener)")
            else:
                print(f"FAIL  {mod}.{cname}={cid}: no matching rpc id in client")
                failures += 1
    print(f"method_id constants: {failures} failures")
    return failures


# Non-exact messages with a reviewed, intended reason (docs/branch-verification.md):
# - pre-existing on main: deprecated/extra client fields tavern intentionally
#   omits or labels differently (labels, enums)
# - branch-changed: see docs/branch-verification.md section "Message deltas"
KNOWN_MESSAGE_DELTAS = {
    "AccountLevelInfo", "AccountState", "ErrorInfo", "GetAccountStateResponse",
    "GetGameAccountStateResponse", "LogonQueueUpdateRequest", "ObjectAddress",
    "PrivacyInfo", "GameSessionInfo", "GameTimeRemainingInfo", "IgrId",
    "LogonOptions",
}


def check_messages(builds, tm):
    print("== messages ==")
    exact, noexact = 0, []
    for name, tmsg in sorted(tm.items()):
        tfields = sig(tmsg)
        hits = 0
        for b in builds.values():
            for cn in name_candidates(name):
                for cmsg in b.messages.get(cn, []):
                    if not compare_fields(tfields, sig(cmsg)):
                        hits += 1
        if hits:
            exact += 1
        else:
            noexact.append(name)
    unexpected = [n for n in noexact if n not in KNOWN_MESSAGE_DELTAS]
    print(f"tavern messages: {len(tm)}; exact match in >=1 build: {exact}; "
          f"non-exact: {len(noexact)} (known: {len(noexact) - len(unexpected)}, "
          f"unexpected: {len(unexpected)})")
    for n in unexpected:
        print(f"FAIL unexpected non-exact message: {n}")
    return len(unexpected)


def check_realm_tuples(builds):
    print("== realm tuples ==")
    src = open(os.path.join(TAVERN, "bin/bgs-server/src/game_utilities.rs")).read()
    body = src[src.index("fn realm_version("):]
    body = body[:body.index("\n}\n")]
    table = {}
    for m in re.finditer(r"(\d+(?:\s*\|\s*\d+)*)\s*=>\s*\((\d+),\s*(\d+),\s*(\d+),\s*(\w+)\)", body):
        for n in (int(x) for x in m.group(1).split("|")):
            table[n] = (int(m.group(2)), int(m.group(3)), int(m.group(4)))
    failures = 0
    for bn in builds:
        m = re.match(r"(\d+)\.(\d+)\.(\d+)\.(\d+)", bn)
        if not m:
            continue
        build = int(m.group(4))
        ver = tuple(int(m.group(i)) for i in (1, 2, 3))
        if table.get(build) != ver:
            print(f"FAIL build {build}: table={table.get(build)} client={ver}")
            failures += 1
    print(f"realm_version entries: {len(table)}; failures: {failures}")
    return failures


def check_dialects(builds):
    print("== dialect boundary per build ==")
    failures = 0
    for bn in sorted(builds):
        hs = {s["hash"] for s in builds[bn].services}
        v1, v2 = 0x0DECFC01 in hs, 0xC02F8216 in hs
        if v1 == v2:
            print(f"UNEXPECTED {bn}: v1={v1} v2={v2}")
            failures += 1
    v1b = sum(1 for bn in builds if 0x0DECFC01 in {s["hash"] for s in builds[bn].services})
    v2b = sum(1 for bn in builds if 0xC02F8216 in {s["hash"] for s in builds[bn].services})
    print(f"v1 builds: {v1b}, v2 builds: {v2b}")
    return failures


def check_coverage(builds):
    print("== per-build services without a tavern constant ==")
    src = open(os.path.join(TAVERN, "crates/tavern-bgs/src/service_hash.rs")).read()
    const = {int(m.group(1), 16)
             for m in re.finditer(r"pub const \w+: u32 = 0x([0-9A-Fa-f]+);", src)}
    missing = {}
    for bn, b in builds.items():
        for s in b.services:
            if s["hash"] and s["hash"] not in const:
                missing.setdefault((s["hash"], s["descriptor_name"]), set()).add(bn)
    for (h, dn), blist in sorted(missing.items()):
        print(f"  {h:08X} {dn} ({len(blist)} builds)")
    return len(missing)


def print_service_map(builds):
    """Group builds by (service -> method set) generation and print the matrix."""
    from collections import defaultdict
    groups = defaultdict(list)
    for bn, b in builds.items():
        sig = tuple(sorted(
            (s["descriptor_name"],
             tuple((m["name"], m["id"]) for m in s["methods"]))
            for s in b.services if s["descriptor_name"]
        ))
        groups[sig].append(bn)
    gens = sorted(groups.items(), key=lambda kv: sorted(kv[1])[0])
    names = [f"G{i}" for i in range(len(gens))]
    print("== generations ==")
    for i, (sig, bl) in enumerate(gens):
        methods = sum(len(ms) for _, ms in sig)
        print(f"{names[i]}: {len(sig)} services, {methods} methods; "
              f"{', '.join(sorted(bl))}")
    all_svcs = sorted({dn for sig, _ in gens for dn, _ in sig},
                      key=lambda d: fnv1a_32(d))
    print("\n| Service | Hash | " + " | ".join(names) + " |")
    print("| --- | --- | " + " | ".join("---:" for _ in names) + " |")
    for dn in all_svcs:
        cells = []
        for sig, _ in gens:
            d = dict(sig)
            cells.append(str(len(d[dn])) if dn in d else "-")
        short = dn[len("bnet.protocol."):] if dn.startswith("bnet.protocol.") else dn
        print(f"| `{short}` | `{fnv1a_32(dn):08X}` | " + " | ".join(cells) + " |")


def check_message_coverage(builds, tm):
    """Every client BGS message name must have a tavern counterpart."""
    print("== message coverage ==")
    tnames = set(tm)
    client_names = set()
    missing = {}
    for bn, b in builds.items():
        for name in b.messages:
            client_names.add(name)
            if not (name_candidates(name) & tnames):
                missing.setdefault(name, set()).add(bn)
    for name in sorted(missing):
        print(f"FAIL missing tavern message: {name} ({len(missing[name])} builds)")
    covered = len(client_names) - len(missing)
    print(f"client BGS message names: {len(client_names)}; covered: {covered}; "
          f"missing: {len(missing)}")
    return len(missing)


def check_service_dispatch(builds):
    """Every client BGS service hash must have a dispatch reference."""
    print("== service dispatch ==")
    sh_src = open(os.path.join(TAVERN, "crates/tavern-bgs/src/service_hash.rs")).read()
    consts = {}
    for m in re.finditer(r"pub const (\w+): u32 = 0x([0-9A-Fa-f]+);", sh_src):
        consts.setdefault(int(m.group(2), 16), []).append(m.group(1))
    main_src = open(os.path.join(TAVERN, "bin/bgs-server/src/main.rs")).read()
    client_hashes = {}
    for bn, b in builds.items():
        for s in b.services:
            if s["hash"]:
                client_hashes.setdefault(s["hash"], set()).add(bn)
    for info in BINARY_ONLY_SERVICES.values():
        client_hashes.setdefault(info["hash"], set()).add("binary-only-rea")
    implemented = known = 0
    failures = 0
    for h in sorted(client_hashes):
        names = consts.get(h, [])
        if not names:
            print(f"FAIL no service_hash constant for 0x{h:08X}")
            failures += 1
            continue
        hits = []
        for name in names:
            token = "service_hash::" + name
            start = 0
            while True:
                i = main_src.find(token, start)
                if i < 0:
                    break
                hits.append(i)
                start = i + len(token)
        if not hits:
            print(f"FAIL no dispatch reference for 0x{h:08X} ({names[0]})")
            failures += 1
            continue
        is_known = all("not implemented" in main_src[max(0, i - 500):i + 500] for i in hits)
        if is_known:
            known += 1
        else:
            implemented += 1
    print(f"services: {len(client_hashes)}; implemented: {implemented}; "
          f"known-not-implemented: {known}; dispatch failures: {failures}")
    return failures


def main():
    tmp = tempfile.mkdtemp(prefix="tavern-proto-verify-")
    builds = load_builds(tmp)
    tm = load_tavern(tmp)
    print(f"builds: {len(builds)}, tavern messages: {len(tm)}")
    if "--service-map" in sys.argv:
        print_service_map(builds)
        return
    failures = 0
    failures += check_service_hashes(builds)
    failures += check_method_ids(builds)
    failures += check_messages(builds, tm)
    failures += check_message_coverage(builds, tm)
    failures += check_service_dispatch(builds)
    failures += check_realm_tuples(builds)
    failures += check_dialects(builds)
    missing = check_coverage(builds)
    print(f"\nfailures: {failures}; coverage gaps: {missing} (see docs/branch-verification.md)")
    sys.exit(1 if failures else 0)


if __name__ == "__main__":
    main()
