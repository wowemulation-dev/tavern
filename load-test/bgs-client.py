#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
#
# BGS WebSocket client for testing the login queue.
#
# Connects to the BGS server (default ws://localhost:8119) and sends a
# LogonRequest with allow_logon_queue_notifications=true. If queued,
# prints queue position updates until LogonQueueEnd is received.
#
# Usage:
#   python3 load-test/bgs-client.py --server ws://localhost:8119
#   python3 load-test/bgs-client.py --server ws://localhost:8119 --email test@example.com

import argparse
import struct
import sys
import os

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "bgs_proto"))
import bgs_pb2  # noqa: E402

try:
    import websocket  # noqa: E402
except ImportError:
    print("install websocket-client: pip3 install --user websocket-client")
    sys.exit(1)

# Service hash constants (from tavern-bgs/service_hash.rs)
AUTHENTICATION_CLIENT_V1 = 0x71240E35
AUTHENTICATION_SERVER_V1 = 0x0DECFC01
CONNECTION_SERVICE = 0x65446991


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


def run(server, email, password):
    ws = websocket.create_connection(
        server, subprotocols=["v1.rpc.battle.net"], timeout=30
    )
    print(f"Connected to {server}")

    # --- Connect ---
    cr = bgs_pb2.ConnectRequest()
    cr.use_bindless_rpc = True
    cr_bytes = cr.SerializeToString()
    hdr = make_header(CONNECTION_SERVICE, 1)
    ws.send_binary(frame_message(hdr, cr_bytes))

    data = ws.recv()
    resp_hdr, resp_body = parse_frame(data)
    if resp_hdr and resp_hdr.is_response:
        cr_resp = bgs_pb2.ConnectResponse()
        if resp_body:
            cr_resp.ParseFromString(resp_body)
        print(
            f"ConnectResponse: server_id={cr_resp.server_id.label if cr_resp.HasField('server_id') else '?'}"
        )

    # --- Logon ---
    lr = bgs_pb2.LogonRequest()
    lr.program = "WoW"
    lr.platform = "Win"
    lr.locale = "enUS"
    lr.email = email
    lr.application_version = 31650
    lr.allow_logon_queue_notifications = True
    lr_bytes = lr.SerializeToString()

    logon_hdr = make_header(AUTHENTICATION_SERVER_V1, 1)
    ws.send_binary(frame_message(logon_hdr, lr_bytes))

    data = ws.recv()
    push_hdr, push_body = parse_frame(data)

    if push_hdr is None:
        print("No response to LogonRequest")
        ws.close()
        return

    # Check if it's a queue update (method 12) or a NoData response
    method_id = push_hdr.method_id if push_hdr.HasField("method_id") else None

    if method_id == 12:
        q = bgs_pb2.LogonQueueUpdateRequest()
        if push_body:
            q.ParseFromString(push_body)
        print(
            f"Queued! Position={q.position}, ETA={q.estimated_time}s"
            if q.HasField("estimated_time")
            else f"Queued! Position={q.position}"
        )

        # Wait for LogonQueueEnd (method 13)
        data = ws.recv()
        end_hdr, _ = parse_frame(data)
        if end_hdr and end_hdr.method_id == 13:
            print("LogonQueueEnd received — re-sending Logon")
        else:
            print(
                f"Unexpected frame after queue (method_id={end_hdr.method_id if end_hdr else '?'})"
            )

        # Re-send LogonRequest now that a slot is available
        ws.send_binary(frame_message(logon_hdr, lr_bytes))
        data = ws.recv()
        resp_hdr2, _ = parse_frame(data)
        if resp_hdr2 and resp_hdr2.is_response:
            print("LogonResponse (NoData) — login accepted")
        resp_hdr2, _ = parse_frame(data)
        if resp_hdr2 and resp_hdr2.is_response:
            print("LogonResponse (NoData) — login accepted")
    elif push_hdr.is_response:
        print("LogonResponse (NoData) — direct, no queue")
    else:
        print(
            f"Unexpected frame: method_id={method_id}, is_response={push_hdr.is_response}"
        )

    ws.close()
    print("Done")


def main():
    p = argparse.ArgumentParser(
        prog="bgs-client", description="BGS WebSocket login queue test client"
    )
    p.add_argument("--server", "-s", default="ws://localhost:8119")
    p.add_argument("--email", "-e", default="test@example.com")
    p.add_argument("--password", "-p", default="password")
    args = p.parse_args()
    run(args.server, args.email, args.password)


if __name__ == "__main__":
    main()
