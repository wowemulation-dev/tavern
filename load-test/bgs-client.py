#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
#
# BGS WebSocket client for synthetic testing of the Tavern BGS server.
#
# Connects to the BGS server (default ws://localhost:8119, subprotocol
# `v1.rpc.battle.net`) and drives the login flows:
#
#   v1 (1.13.x dialect):  LogonRequest -> VerifyWebCredentials (ticket)
#                         -> GenerateSSOToken; character flow continues
#                         into the realm-list/realm-join commands.
#   v2 (1.15.9+/1.60.1/5.5.4+ and bna 2.50.6 dialect): LogonRequestV2
#                         -> OnExternalChallenge -> web login (HTTP)
#                         -> VerifyAuthToken -> OnLogonComplete; the
#                         cached-token flow re-logons with a token from
#                         GenerateAuthToken. The desktop flows add
#                         CreateSession/RestoreSession/DestroySession
#                         with the SessionListener pushes.
#
# The v2 browser leg is mirrored from Tavern's own account-server
# implementation (the real-client challenge URL format is capture-
# unverified, PLAN §A2): the client POSTs the challenge URL it received
# in OnExternalChallenge, handling the LEGAL/AUTHENTICATOR/DONE states.
#
# Usage:
#   python3 load-test/bgs-client.py --flow v2logon -e test@example.com -p secret
#   python3 load-test/bgs-client.py --flow full --ticket "$(bash dev/ticket.sh 1001)"

import argparse
import json
import os
import struct
import sys
import urllib.error
import urllib.request

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "bgs_proto"))
import bgs_pb2  # noqa: E402

try:
    import websocket  # noqa: E402
except ImportError:
    print("install websocket-client: pip3 install --user websocket-client")
    sys.exit(1)

# Service hash constants (from tavern-bgs/service_hash.rs; the v2 set
# re-verified against the 1.60.1.71619 descriptors, 2026-12-26)
AUTHENTICATION_CLIENT_V1 = 0x71240E35
AUTHENTICATION_SERVER_V1 = 0x0DECFC01
CONNECTION_SERVICE = 0x65446991
ACCOUNT_SERVICE = 0x62DA0891
GET_ACCOUNT_STATE = 30
GET_GAME_ACCOUNT_STATE = 31

AUTHENTICATION_SERVER_V2 = 0xC02F8216
AUTHENTICATION_LISTENER_V2 = 0x9DA8116B
ACCOUNT_SERVICE_V2 = 0x22DC2464
GAME_UTILITIES_V2 = 0x5DBB51C2
SESSION_SERVICE_V2 = 0x7B37D770
SESSION_LISTENER_V2 = 0xBCA72135

# v2 AuthenticationService method ids (shared by the game client and the
# desktop app) and v2 AuthenticationListener push ids.
V2_LOGON = 1
V2_VERIFY_AUTH_TOKEN = 2
V2_GENERATE_AUTH_TOKEN = 3
V2_ON_LOGON_COMPLETE = 1
V2_ON_EXTERNAL_CHALLENGE = 4

# SessionService / SessionListener ids (bna 2.50.6 session_service.proto /
# session_listener.proto; there is no listener method 3).
SESSION_CREATE = 1
SESSION_RESTORE = 2
SESSION_DESTROY = 3
SESSION_ON_CREATED = 1
SESSION_ON_DESTROYED = 2

# v2 AccountService method ids (1.60.1.70245 descriptors).
V2_GET_ACCOUNT_INFO = 101
V2_GET_GAME_ACCOUNT_LINKS = 108
V2_GET_GAME_ACCOUNT_INFO = 201

# BGS result code constants (from tavern-bgs/result_code.rs)
ERROR_OK = 0
ERROR_GAME_ACCOUNT_NO_TIME = 30
ERROR_GAME_ACCOUNT_SUSPENDED = 33
ERROR_GAME_ACCOUNT_BANNED = 52
ERROR_SESSION_DUPLICATE = 60
ERROR_SESSION_DISCONNECTED = 61
ERROR_ADMIN_KICK = 70
ERROR_SERVER_SHUTTING_DOWN = 92
ERROR_BATTLENET_ACCOUNT_BANNED = 96

ERROR_LABELS = {
    0: "ok",
    30: "no game time",
    33: "suspended",
    52: "banned",
    60: "session duplicate",
    61: "disconnected",
    70: "admin kick",
    92: "server shutdown",
    96: "bnet account banned",
}


def make_header(service_hash, method_id, token=0, is_response=False):
    """Build a Header protobuf message."""
    h = bgs_pb2.Header()
    h.service_id = 1
    h.service_hash = service_hash
    if method_id is not None:
        h.method_id = method_id
    h.token = token
    if is_response:
        h.is_response = True
    return h


def frame_message(header, body_bytes=None):
    """Serialise a frame: 2-byte BE header size + Header + optional body."""
    header_bytes = header.SerializeToString()
    frame = struct.pack(">H", len(header_bytes))
    frame += header_bytes
    if body_bytes:
        frame += body_bytes
    return frame


def parse_frame(data):
    """Parse a binary frame into (header, body_bytes_or_None)."""
    if len(data) < 2:
        return None, None
    hdr_len = struct.unpack(">H", data[:2])[0]
    if len(data) < 2 + hdr_len:
        return None, None
    header_bytes = data[2 : 2 + hdr_len]
    header = bgs_pb2.Header()
    header.ParseFromString(header_bytes)
    body_start = 2 + hdr_len
    body = data[body_start:] if body_start < len(data) else None
    return header, body


def run_logon(ws, email, ticket=None):
    """Logon + optionally VerifyWebCredentials + GenerateSSOToken.
    Returns SSO token bytes if available."""
    lr = bgs_pb2.LogonRequest()
    lr.program = "WoW"
    lr.platform = "Win"
    lr.locale = "enUS"
    lr.email = email
    lr.application_version = 31650
    lr.allow_logon_queue_notifications = True
    ws.send_binary(frame_message(make_header(AUTHENTICATION_SERVER_V1, 1), lr.SerializeToString()))

    hdr, body = recv_or_fail(ws)
    if hdr is None:
        print("Logon: no response")
        return None

    # Handle queue
    while hdr.method_id == 12:
        q = bgs_pb2.LogonQueueUpdateRequest()
        if body:
            q.ParseFromString(body)
        print(f"  Queue: position={q.position}")
        hdr, body = recv_or_fail(ws)

    if hdr.is_response:
        print("  Logon: NoData")
    else:
        print(f"  Logon: unexpected method {hdr.method_id}")
        return None

    if not ticket:
        return None

    # VerifyWebCredentials
    vw = bgs_pb2.VerifyWebCredentialsRequest()
    vw.web_credentials = ticket.encode()
    ws.send_binary(frame_message(make_header(AUTHENTICATION_SERVER_V1, 7), vw.SerializeToString()))
    hdr, _ = recv_or_fail(ws)
    if hdr.is_response and hdr.status == 0:
        print("  VWC: ok")
    else:
        print(f"  VWC: fail ({hdr.status})")
        return None

    # Read OnLogonComplete push
    hdr, body = recv_or_fail(ws)
    if hdr.method_id == 5:
        print("  OnLogonComplete: received")
        lr = bgs_pb2.LogonResult()
        if body:
            lr.ParseFromString(body)
        query_account_state(ws, lr.game_account_id)

    # GenerateSSOToken
    gs = bgs_pb2.GenerateSSOTokenRequest()
    ws.send_binary(frame_message(make_header(AUTHENTICATION_SERVER_V1, 5), gs.SerializeToString()))
    hdr, body = recv_or_fail(ws)
    if hdr.is_response and hdr.status == 0 and body:
        resp = bgs_pb2.GenerateSSOTokenResponse()
        resp.ParseFromString(body)
        if resp.sso_id:
            print(f"  SSOT: {resp.sso_id.hex()[:16]}...")
            return resp.sso_id
    print("  SSOT: none")
    return None


def query_account_state(ws, game_account_ids):
    """Mirror the 1.13.2 login gate: pull the account state, then the
    first offered game account's state.

    The real client never sends SelectGameAccount (auth method 6 is
    deprecated and undispatched; the realm join carries the selection).
    The gate instead reads AccountService GetAccountState (method 30,
    the game-account list) and GetGameAccountState (method 31, the
    selected account's licenses/game-time/status), then auto-selects
    when exactly one account is offered. This helper replays those two
    calls so the test observes the same server data the client gate
    consumes."""
    if len(game_account_ids) == 0:
        return

    # GetAccountState: the account-level state + game-account list.
    names = {}
    try:
        ws.send_binary(frame_message(make_header(ACCOUNT_SERVICE, GET_ACCOUNT_STATE), None))
        hdr, body = recv_or_fail(ws)
        if hdr.is_response and hdr.status == 0 and body:
            resp = bgs_pb2.GetAccountStateResponse()
            resp.ParseFromString(body)
            ids = [h.id for gl in resp.state.game_accounts for h in gl.handle]
            for ga_id, gli in zip(ids, resp.state.game_level_info):
                if gli.name:
                    names[ga_id] = gli.name
    except Exception:
        pass  # continue with raw ids if GetAccountState fails

    first = game_account_ids[0]
    picked = names.get(first.low, str(first.low))
    print(
        f"  AccountState: {len(game_account_ids)} game account(s), ",
        f"selected {picked} (id {first.low})",
    )

    # GetGameAccountState for the selected account (the gate's data source).
    try:
        req = bgs_pb2.GetGameAccountStateRequest()
        req.game_account_id.CopyFrom(first)
        ws.send_binary(
            frame_message(
                make_header(ACCOUNT_SERVICE, GET_GAME_ACCOUNT_STATE),
                req.SerializeToString(),
            )
        )
        hdr, body = recv_or_fail(ws)
        if hdr.is_response and hdr.status == 0 and body:
            resp = bgs_pb2.GetGameAccountStateResponse()
            resp.ParseFromString(body)
            gli = resp.state.game_level_info
            print(
                "  GameAccountState: name=",
                gli.name if gli.name else "?",
                " licenses=",
                [lic.id for lic in gli.licenses],
            )
        else:
            print(f"  GameAccountState: fail ({hdr.status})")
    except Exception:
        print("  GameAccountState: query failed")


def _jsessionid(set_cookies):
    """Pull the JSESSIONID value out of Set-Cookie headers."""
    for raw in set_cookies or []:
        for part in raw.split(";"):
            key, _, value = part.partition("=")
            if key.strip() == "JSESSIONID":
                return value.strip()
    return None


def _web_post(url, form, cookie=None, depth=0):
    """POST a JSON login form; follow LEGAL/AUTHENTICATOR states via
    next_url with the JSESSIONID cookie. Returns the login_ticket on
    DONE, else None."""
    if depth > 4:
        print("  web login: too many challenge states")
        return None
    req = urllib.request.Request(
        url,
        data=json.dumps(form).encode(),
        headers={"Content-Type": "application/json"},
    )
    if cookie:
        req.add_header("Cookie", f"JSESSIONID={cookie}")
    try:
        with urllib.request.urlopen(req, timeout=15) as resp:
            data = json.loads(resp.read())
            cookies = resp.headers.get_all("Set-Cookie")
    except urllib.error.HTTPError as e:
        print(f"  web login: HTTP {e.code}")
        return None
    except urllib.error.URLError as e:
        print(f"  web login: unreachable ({e.reason})")
        return None

    state = data.get("authentication_state")
    if state == "DONE":
        print("  web login: DONE (challenge token bound)")
        return data.get("login_ticket")
    next_url = data.get("next_url")
    if not next_url:
        print(f"  web login: unexpected state {state!r}")
        return None
    jsessionid = _jsessionid(cookies)
    if state == "LEGAL":
        form = {
            "inputs": [
                {"input_id": "accept_beula", "value": "true"},
                {"input_id": "accept_chat", "value": "true"},
            ]
        }
        return _web_post(next_url, form, jsessionid, depth + 1)
    if state == "AUTHENTICATOR":
        # Placeholder MFA: the account server accepts any non-empty code
        # until real MFA is wired up (client_login.rs).
        form = {"inputs": [{"input_id": "authenticator_input", "value": "12345678"}]}
        return _web_post(next_url, form, jsessionid, depth + 1)
    print(f"  web login: unexpected state {state!r}")
    return None


def web_login(url, email, password):
    """The browser leg of the v2 challenge: POST credentials to the URL
    the server pushed in OnExternalChallenge."""
    form = {
        "inputs": [
            {"input_id": "account_name", "value": email},
            {"input_id": "password", "value": password},
        ]
    }
    return _web_post(url, form)


def recv_v2_pair(ws, push_method):
    """Collect the NoData response and one push frame (given listener
    method id) after a completing call. Either can arrive first; a
    non-zero response status ends the wait (the failure path sends no
    push). Returns (response_header, push_body) or (None, None)."""
    resp = push_body = None
    for _ in range(8):
        hdr, body = recv_or_fail(ws)
        if resp is None and hdr.is_response:
            resp = hdr
        elif push_body is None and not hdr.is_response and hdr.method_id == push_method:
            push_body = body
        if resp is not None and (push_body is not None or resp.status != 0):
            break
    return resp, push_body


def v2_collect_logon_complete(ws, label):
    """After a completing call: NoData response + OnLogonComplete push
    (v2 listener method 1). Returns the LogonRecord or None."""
    resp, body = recv_v2_pair(ws, V2_ON_LOGON_COMPLETE)
    if resp is None or body is None:
        print(f"  {label}: missing response or OnLogonComplete")
        return None
    if resp.status != 0:
        print(f"  {label}: status {resp.status}")
        return None
    note = bgs_pb2.LogonCompleteNotification()
    note.ParseFromString(body)
    if note.error_code:
        label_txt = ERROR_LABELS.get(note.error_code, f"code {note.error_code}")
        print(f"  {label}: OnLogonComplete error {label_txt}")
        return None
    record = note.record
    handles = ", ".join(f"{g.id}/{g.title_id}" for g in record.game_account)
    print(
        f"  {label}: account_id={record.account_id} "
        f"battle_tag={record.battle_tag or '?'} game_accounts=[{handles}]"
    )
    return record


def run_v2_challenge_logon(ws, email, password):
    """LogonRequestV2 -> NoData + OnExternalChallenge -> web login ->
    VerifyAuthToken -> OnLogonComplete. Returns the LogonRecord."""
    req = bgs_pb2.LogonRequestV2()
    req.title_id = 0x00576F57  # "WoW"
    req.platform = "Win"
    req.locale = "enUS"
    req.application_version = 71619  # pinned Forever build
    ws.send_binary(frame_message(make_header(AUTHENTICATION_SERVER_V2, V2_LOGON), req.SerializeToString()))

    resp = challenge = None
    for _ in range(8):
        hdr, body = recv_or_fail(ws)
        if resp is None and hdr.is_response:
            resp = hdr
        elif challenge is None and not hdr.is_response and hdr.method_id == V2_ON_EXTERNAL_CHALLENGE:
            challenge = body
        if resp is not None and (challenge is not None or resp.status != 0):
            break
    if resp is None or challenge is None:
        print("  v2 logon: missing NoData response or challenge push")
        return None
    if resp.status != 0:
        print(f"  v2 logon: status {resp.status}")
        return None
    print("  v2 logon: NoData")

    note = bgs_pb2.ExternalChallengeNotification()
    note.ParseFromString(challenge)
    url = note.payload.decode()
    print(f"  challenge: type={note.payload_type} token={note.request_token[:8]}...")

    if web_login(url, email, password) is None:
        return None

    vat = bgs_pb2.VerifyAuthTokenRequest()
    vat.auth_token = note.request_token.encode()
    ws.send_binary(
        frame_message(make_header(AUTHENTICATION_SERVER_V2, V2_VERIFY_AUTH_TOKEN), vat.SerializeToString())
    )
    return v2_collect_logon_complete(ws, "VerifyAuthToken")


def run_v2_cached_logon(ws, cached_token):
    """LogonRequestV2 with logon_options.auth_token: a valid cached token
    completes the logon without a challenge. Returns the LogonRecord."""
    req = bgs_pb2.LogonRequestV2()
    req.title_id = 0x00576F57
    req.platform = "Win"
    req.locale = "enUS"
    req.application_version = 71619
    req.logon_options.auth_token = cached_token.encode()
    ws.send_binary(frame_message(make_header(AUTHENTICATION_SERVER_V2, V2_LOGON), req.SerializeToString()))
    return v2_collect_logon_complete(ws, "cached logon")


def run_generate_auth_token(ws):
    """GenerateAuthToken (v2 auth method 3): needs an authenticated
    session; returns the cached token (hex text) or None."""
    req = bgs_pb2.GenerateAuthTokenRequest()
    req.title_id = 0x00576F57
    ws.send_binary(
        frame_message(make_header(AUTHENTICATION_SERVER_V2, V2_GENERATE_AUTH_TOKEN), req.SerializeToString())
    )
    hdr, body = recv_or_fail(ws)
    if not hdr.is_response or hdr.status != 0 or not body:
        print(f"  GenerateAuthToken: fail (status {hdr.status})")
        return None
    resp = bgs_pb2.GenerateAuthTokenResponse()
    resp.ParseFromString(body)
    token = resp.auth_token.decode()
    print(f"  GenerateAuthToken: {token[:12]}... ({len(token)} hex chars)")
    return token


def run_v2_account_queries(ws, record):
    """Exercise the v2 AccountService: GetAccountInfo (101),
    GetGameAccountLinks (108), GetGameAccountInfo (201)."""
    try:
        ws.send_binary(frame_message(make_header(ACCOUNT_SERVICE_V2, V2_GET_ACCOUNT_INFO), None))
        hdr, body = recv_or_fail(ws)
        if hdr.is_response and hdr.status == 0 and body:
            resp = bgs_pb2.GetAccountInfoResponseV2()
            resp.ParseFromString(body)
            info = resp.info
            print(
                f"  GetAccountInfo(v2): email={info.email or '?'} "
                f"country={info.country or '?'} battle_tag={info.battle_tag or '?'}"
            )
        else:
            print(f"  GetAccountInfo(v2): fail (status {hdr.status})")
    except Exception as e:  # noqa: BLE001
        print(f"  GetAccountInfo(v2): query failed ({e})")

    try:
        ws.send_binary(frame_message(make_header(ACCOUNT_SERVICE_V2, V2_GET_GAME_ACCOUNT_LINKS), None))
        hdr, body = recv_or_fail(ws)
        if hdr.is_response and hdr.status == 0 and body:
            resp = bgs_pb2.GetGameAccountLinksResponse()
            resp.ParseFromString(body)
            handles = [f"{h.id}/{h.title_id}" for h in resp.links.handles]
            print(f"  GetGameAccountLinks(v2): {handles}")
        else:
            print(f"  GetGameAccountLinks(v2): fail (status {hdr.status})")
    except Exception as e:  # noqa: BLE001
        print(f"  GetGameAccountLinks(v2): query failed ({e})")

    if not record.game_account:
        return
    try:
        req = bgs_pb2.GetGameAccountInfoRequest()
        req.game_account.CopyFrom(record.game_account[0])
        ws.send_binary(
            frame_message(make_header(ACCOUNT_SERVICE_V2, V2_GET_GAME_ACCOUNT_INFO), req.SerializeToString())
        )
        hdr, body = recv_or_fail(ws)
        if hdr.is_response and hdr.status == 0 and body:
            resp = bgs_pb2.GetGameAccountInfoResponse()
            resp.ParseFromString(body)
            print(f"  GetGameAccountInfo(v2): id={resp.info.account_id} name={resp.info.name}")
        else:
            print(f"  GetGameAccountInfo(v2): fail (status {hdr.status})")
    except Exception as e:  # noqa: BLE001
        print(f"  GetGameAccountInfo(v2): query failed ({e})")


def run_session_create(ws, record):
    """CreateSession (SessionService 1): responds with SessionId +
    SessionVariables and pushes OnSessionCreated carrying the session
    key. Returns (session_id bytes, session_key hex) or (None, None)."""
    req = bgs_pb2.CreateSessionRequest()
    if record.game_account:
        req.game_account.CopyFrom(record.game_account[0])
    ws.send_binary(frame_message(make_header(SESSION_SERVICE_V2, SESSION_CREATE), req.SerializeToString()))
    resp = created = None
    for _ in range(8):
        hdr, body = recv_or_fail(ws)
        if resp is None and hdr.is_response:
            resp = (hdr, body)
        elif created is None and not hdr.is_response and hdr.method_id == SESSION_ON_CREATED:
            created = body
        if resp is not None and (created is not None or resp[0].status != 0):
            break
    if resp is None:
        print("  CreateSession: no response")
        return None, None
    if resp[0].status != 0:
        print(f"  CreateSession: fail (status {resp[0].status})")
        return None, None
    if created is None:
        print("  CreateSession: missing OnSessionCreated push")
        return None, None

    out = bgs_pb2.CreateSessionResponse()
    out.ParseFromString(resp[1])
    note = bgs_pb2.SessionCreatedNotification()
    note.ParseFromString(created)
    vars_txt = (
        f"creation_timeout_s={out.variables.creation_timeout_s} "
        f"mark_alive={out.variables.recommended_mark_alive_interval_s}/"
        f"{out.variables.max_mark_alive_interval_s}"
    )
    key = note.session_key.key if note.session_key else b""
    print(f"  CreateSession: ok ({vars_txt})")
    if key:
        print(f"  OnSessionCreated: session_key={key.hex()[:16]}...")
    else:
        print("  OnSessionCreated: no key issued")
    instance = out.session_id.instance_id if out.session_id else ""
    return instance.encode(), key.hex()


def run_session_destroy(ws):
    """DestroySession (SessionService 3): NoData response frame +
    OnSessionDestroyed push."""
    req = bgs_pb2.DestroySessionRequest()
    ws.send_binary(frame_message(make_header(SESSION_SERVICE_V2, SESSION_DESTROY), req.SerializeToString()))
    resp = destroyed = None
    for _ in range(8):
        hdr, body = recv_or_fail(ws)
        if resp is None and hdr.is_response:
            resp = hdr
        elif destroyed is None and not hdr.is_response and hdr.method_id == SESSION_ON_DESTROYED:
            destroyed = body
        if resp is not None and (destroyed is not None or resp.status != 0):
            break
    if resp is None:
        print("  DestroySession: no response")
        return
    if resp.status != 0:
        print(f"  DestroySession: fail (status {resp.status})")
        return
    if destroyed is None:
        print("  DestroySession: missing OnSessionDestroyed push")
        return
    note = bgs_pb2.SessionDestroyedNotification()
    note.ParseFromString(destroyed)
    account = note.session_id.account_id if note.session_id else "?"
    print(f"  DestroySession: ok (OnSessionDestroyed account_id={account})")


def run_session_restore(ws, record, session_key_hex):
    """RestoreSession (SessionService 2) with the key issued by a
    previous CreateSession: responds with SessionId + variables and
    pushes OnSessionCreated. The identity carries the account and the
    first game-account handle from the LogonRecord."""
    req = bgs_pb2.RestoreSessionRequest()
    req.identity.account = record.account_id
    if record.game_account:
        req.identity.game_account.CopyFrom(record.game_account[0])
    req.session_key = bytes.fromhex(session_key_hex)
    ws.send_binary(frame_message(make_header(SESSION_SERVICE_V2, SESSION_RESTORE), req.SerializeToString()))
    resp = created = None
    for _ in range(8):
        hdr, body = recv_or_fail(ws)
        if resp is None and hdr.is_response:
            resp = (hdr, body)
        elif created is None and not hdr.is_response and hdr.method_id == SESSION_ON_CREATED:
            created = body
        if resp is not None and (created is not None or resp[0].status != 0):
            break
    if resp is None:
        print("  RestoreSession: no response")
        return None
    if resp[0].status != 0:
        print(f"  RestoreSession: fail (status {resp[0].status})")
        return None
    if created is None:
        print("  RestoreSession: missing OnSessionCreated push")
        return None
    out = bgs_pb2.RestoreSessionResponse()
    out.ParseFromString(resp[1])
    instance = out.session_id.instance_id if out.session_id else ""
    print(f"  RestoreSession: ok (instance {instance[:12]}...)")
    return instance.encode()


def run_v2_flow(ws, ws_url, flow, email, password):
    """Drive one v2 flow on an already-connected websocket."""
    if flow == "v2logon":
        record = run_v2_challenge_logon(ws, email, password)
        if record:
            run_v2_account_queries(ws, record)
    elif flow == "v2full":
        record = run_v2_challenge_logon(ws, email, password)
        if not record:
            return
        token = run_generate_auth_token(ws)
        if not token:
            return
        ws.close()
        ws2 = websocket.create_connection(ws_url, subprotocols=["v1.rpc.battle.net"], timeout=30)
        connect(ws2)
        cached = run_v2_cached_logon(ws2, token)
        if cached:
            run_v2_account_queries(ws2, cached)
        do_disconnect(ws2)
        ws2.close()
    elif flow in ("desktop", "desktoprestore"):
        record = run_v2_challenge_logon(ws, email, password)
        if not record:
            return
        _, key = run_session_create(ws, record)
        if flow == "desktop":
            run_session_destroy(ws)
        else:
            if not key:
                print("  desktoprestore: no session key issued; cannot restore")
                return
            token = run_generate_auth_token(ws)
            if not token:
                return
            ws.close()
            ws2 = websocket.create_connection(ws_url, subprotocols=["v1.rpc.battle.net"], timeout=30)
            connect(ws2)
            cached = run_v2_cached_logon(ws2, token)
            if cached:
                run_session_restore(ws2, cached, key)
            do_disconnect(ws2)
            ws2.close()


def run_character_list(ws):
    """After OnLogonComplete, send GameUtilities commands to reach character list."""
    gu_hash = 0x3FC1274D  # GAME_UTILITIES_V1

    # 1. RealmListTicketRequest
    req = bgs_pb2.ClientRequest()
    req.attribute.extend(
        [
            bgs_pb2.Attribute(name="Command_RealmListTicketRequest_v1", value=bgs_pb2.Variant()),
        ]
    )
    ws.send_binary(frame_message(make_header(gu_hash, 1), req.SerializeToString()))
    hdr, body = recv_or_fail(ws)
    if hdr.is_response:
        print("  RealmListTicket: ok")

    # 2. RealmListRequest
    req2 = bgs_pb2.ClientRequest()
    req2.attribute.extend(
        [
            bgs_pb2.Attribute(name="Command_RealmListRequest_v1", value=bgs_pb2.Variant()),
        ]
    )
    ws.send_binary(frame_message(make_header(gu_hash, 1), req2.SerializeToString()))
    hdr, body = recv_or_fail(ws)
    if hdr.is_response:
        print("  RealmList: ok")

    # 3. LastCharPlayed
    req3 = bgs_pb2.ClientRequest()
    req3.attribute.extend(
        [
            bgs_pb2.Attribute(name="Command_LastCharPlayedRequest_v1", value=bgs_pb2.Variant()),
        ]
    )
    ws.send_binary(frame_message(make_header(gu_hash, 1), req3.SerializeToString()))
    hdr, body = recv_or_fail(ws)
    if hdr.is_response:
        print("  LastCharPlayed: ok")

    # 4. CharacterListRequest
    req4 = bgs_pb2.ClientRequest()
    req4.attribute.extend(
        [
            bgs_pb2.Attribute(name="Command_CharacterListRequest_v1", value=bgs_pb2.Variant()),
        ]
    )
    ws.send_binary(frame_message(make_header(gu_hash, 1), req4.SerializeToString()))
    hdr, body = recv_or_fail(ws)
    if hdr.is_response:
        print("  CharacterList: ok")

    # 5. RealmJoinRequest — the pre-realm-join handoff. The server must
    # answer with ServerAddresses (zlib JSON), JoinSecret (32 bytes),
    # RealmJoinTicket and BnetSessionKey (realmlist-flow.md §RealmJoin).
    req5 = bgs_pb2.ClientRequest()
    ra = bgs_pb2.Attribute(name="Param_RealmAddress")
    ra.value.uint_value = 0x01010100
    req5.attribute.extend(
        [
            bgs_pb2.Attribute(name="Command_RealmJoinRequest_v1", value=bgs_pb2.Variant()),
            ra,
        ]
    )
    ws.send_binary(frame_message(make_header(gu_hash, 1), req5.SerializeToString()))
    hdr, body = recv_or_fail(ws)
    if hdr.is_response and hdr.status == 0:
        resp = bgs_pb2.ClientResponse()
        resp.ParseFromString(body)
        by_name = {a.name: a.value.blob_value for a in resp.attribute}
        assert "Param_ServerAddresses" in by_name, "missing Param_ServerAddresses"
        assert "Param_JoinSecret" in by_name, "missing Param_JoinSecret"
        assert "Param_RealmJoinTicket" in by_name, "missing Param_RealmJoinTicket"
        assert "Param_BnetSessionKey" in by_name, "missing Param_BnetSessionKey"
        assert len(by_name["Param_JoinSecret"]) == 32, "JoinSecret must be 32 bytes"

        # ServerAddresses: 4-byte LE uncompressed length + zlib JSON.
        import zlib

        blob = by_name["Param_ServerAddresses"]
        payload = zlib.decompress(blob[4:])
        # TC convention: the payload carries a trailing NUL (prefix = len+1).
        text = payload.decode("utf-8").rstrip("\x00")
        addrs = json.loads(text[len("JSONRealmListServerIPAddresses:") :])
        family = addrs["families"][0]
        assert family["family"] in (1, 2)
        assert family["addresses"][0]["ip"]
        assert family["addresses"][0]["port"] > 0
        print(f"  RealmJoin: ok ({family['addresses'][0]['ip']}:{family['addresses'][0]['port']})")
    else:
        print(f"  RealmJoin: fail (status {hdr.status})")
        sys.exit(1)


class DisconnectError(Exception):
    """Raised when the server sends a ForceDisconnect frame."""

    def __init__(self, error_code, reason):
        self.error_code = error_code
        self.reason = reason
        label = ERROR_LABELS.get(error_code, f"code {error_code}")
        msg = f"ForceDisconnect: {label}"
        if reason:
            msg += f" ({reason})"
        super().__init__(msg)


def recv_or_fail(ws):
    """Receive a frame; raise DisconnectError if it is a ForceDisconnect."""
    data = ws.recv()
    hdr, body = parse_frame(data)
    if hdr is not None and hdr.service_hash == CONNECTION_SERVICE and hdr.method_id == 4:
        code = 0
        reason = ""
        if body:
            dn = bgs_pb2.DisconnectNotification()
            dn.ParseFromString(body)
            code = dn.error_code
            if dn.HasField("reason"):
                reason = dn.reason
        raise DisconnectError(code, reason)
    return hdr, body


def read_disconnect(ws):
    """Try to read a server-initiated disconnect frame and show the reason."""
    try:
        ws.settimeout(1.0)
        recv_or_fail(ws)
        return True
    except DisconnectError as e:
        print(f"  {e}")
        return True
    except Exception:
        pass
    finally:
        ws.settimeout(30)
    return False


def do_disconnect(ws):
    """Send a proper disconnect/logout frame."""
    try:
        ws.send_binary(
            frame_message(make_header(0x65446991, 7), None)
        )  # ConnectionService::RequestDisconnect
    except Exception:
        pass


def connect(ws):
    """ConnectionService Connect handshake."""
    cr = bgs_pb2.ConnectRequest()
    cr.use_bindless_rpc = True
    ws.send_binary(frame_message(make_header(CONNECTION_SERVICE, 1), cr.SerializeToString()))
    hdr, body = recv_or_fail(ws)
    if hdr and hdr.is_response:
        cr_resp = bgs_pb2.ConnectResponse()
        if body:
            cr_resp.ParseFromString(body)
        print(
            f"ConnectResponse: server_id={cr_resp.server_id.label if cr_resp.HasField('server_id') else '?'}"
        )


def run(server, email, password, flow, ticket=None):
    try:
        _run(server, email, password, flow, ticket)
    except DisconnectError as e:
        print(f"  {e}")


def _run(server, email, password, flow, ticket=None):
    ws = websocket.create_connection(server, subprotocols=["v1.rpc.battle.net"], timeout=30)
    print(f"Connected to {server}")
    connect(ws)

    if flow in ("logon", "full", "character"):
        # The ticket is single-use: the server marks it used on
        # VerifyWebCredentials. The caller supplies a fresh one (e.g. from
        # dev/ticket.sh); BTEST-1 remains the backward-compatible default.
        ticket = ticket if ticket else ("BTEST-1" if flow != "logon" else None)
        run_logon(ws, email, ticket)
        # The character commands run on the authenticated connection —
        # the real 1.13.2 client does its realm list and realm join on
        # the same BGS connection it logged on with. (The pre-D1 client
        # reconnected and replayed a session restore against a hash no
        # client descriptor carries; that flow is gone — the desktop
        # flows below exercise the real RestoreSession instead.)
        if flow == "character":
            run_character_list(ws)
    elif flow in ("v2logon", "v2full", "desktop", "desktoprestore"):
        run_v2_flow(ws, server, flow, email, password)

    do_disconnect(ws)
    ws.close()
    print("Done")


def main():
    p = argparse.ArgumentParser(
        prog="bgs-client",
        description="BGS WebSocket client — test the v1 and v2 auth flows",
    )
    p.add_argument("--server", "-s", default="ws://localhost:8119")
    p.add_argument("--email", "-e", default="test@example.com")
    p.add_argument("--password", "-p", default="irrelevant", help="account password for the v2 web-login leg")
    p.add_argument(
        "--flow",
        "-f",
        default="logon",
        choices=[
            "logon",
            "full",
            "character",
            "v2logon",
            "v2full",
            "desktop",
            "desktoprestore",
        ],
        help=(
            "logon=Logon only, full=auth+SSOT, character=full+realm commands, "
            "v2logon=v2 challenge logon+account queries, "
            "v2full=v2logon+GenerateAuthToken+cached re-logon, "
            "desktop=v2 logon+CreateSession/DestroySession, "
            "desktoprestore=desktop+cached re-logon+RestoreSession"
        ),
    )
    p.add_argument(
        "--ticket",
        default=None,
        help="Service ticket for VerifyWebCredentials (default BTEST-1)",
    )
    args = p.parse_args()  # noqa: E501
    run(args.server, args.email, args.password, args.flow, args.ticket)


if __name__ == "__main__":
    main()
