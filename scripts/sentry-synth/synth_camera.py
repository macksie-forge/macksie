#!/usr/bin/env python3
"""Synthetic camera for Sentry's tests — NO hardware, NO network beyond loopback.

Stdlib-only Python plus the machine's own ffmpeg. It is a TEST TOOL: it
binds 127.0.0.1 only, serves generated pictures only, and is started and
stopped by the test that needs it.

Why it exists: ffmpeg can *push* RTSP but cannot *serve* it (its
`-rtsp_flags listen` is the demuxer/receiver side), and no RTSP server
helper (mediamtx, go2rtc) is installed. So this is a tiny RTSP server:
H.264 over RTP-over-TCP (interleaved), multi-client, OPTIONS / DESCRIBE /
SETUP / PLAY / TEARDOWN, optional Basic auth, one ffmpeg source per path
started on the first DESCRIBE and stopped when the last client leaves.

  --mode rtsp   (default)  serve rtsp://127.0.0.1:PORT/<path>
  --mode mjpeg             serve http://127.0.0.1:PORT/<path> as
                           multipart/x-mixed-replace (the "IP-webcam" shape)

Paths (both modes):
  /testsrc  ffmpeg testsrc2 (colour bars + counter)
  /still    flat gray field — NO motion, ever (used to prove "none while quiet")
  /motion   a white square sweeping across the gray field, continuously
  /pulse    gray field; the square sweeps only for 4 s of every 40 s
            (quiet 0-6 s, motion 6-10 s, quiet 10-40 s): motion "on demand"
  /ch0 /ch1 aliases of /pulse (the Cinnado-style main / sub guess)

Prints `PORT=<n>` on stdout once listening (use --port 0 for a free port).
"""
import argparse
import base64
import socket
import struct
import subprocess
import sys
import threading
import time

W, H, FPS = 640, 360, 10

GRAY = f"color=c=gray:size={W}x{H}:rate={FPS}"


def square(enable=None):
    en = f":enable='{enable}'" if enable else ""
    return (
        f"{GRAY}[bg];color=c=white:size=80x80:rate={FPS}[sq];"
        f"[bg][sq]overlay=x='mod(t*160,{W - 80})':y=140{en}"
    )


SOURCES = {
    "testsrc": f"testsrc2=size={W}x{H}:rate={FPS}",
    "still": GRAY,
    "motion": square(),
    "pulse": square("between(mod(t,40),6,10)"),
}
ALIASES = {"ch0": "pulse", "ch1": "pulse", "video": "pulse"}


def lavfi_for(path):
    name = path.strip("/").split("/")[0].split("?")[0]
    name = ALIASES.get(name, name)
    return SOURCES.get(name)


def ffmpeg_cmd(spec, codec_args):
    return [
        "ffmpeg", "-hide_banner", "-loglevel", "error", "-nostdin", "-re",
        "-f", "lavfi", "-i", spec,
    ] + codec_args + ["pipe:1"]


H264_ARGS = ["-c:v", "libopenh264", "-profile:v", "constrained_baseline",
             "-g", str(FPS), "-b:v", "600k", "-an", "-f", "h264"]
MJPEG_ARGS = ["-c:v", "mjpeg", "-q:v", "8", "-an", "-f", "mpjpeg",
              "-boundary_tag", "frame"]


# ---------------------------------------------------------------- RTSP

class Source:
    """One ffmpeg H.264 source feeding every client of a path."""

    def __init__(self, path):
        self.path = path
        self.lock = threading.Lock()
        self.clients = []  # RtspClient
        self.sps = None
        self.pps = None
        self.proc = None
        self.ready = threading.Event()

    def start(self):
        spec = lavfi_for(self.path)
        self.proc = subprocess.Popen(ffmpeg_cmd(spec, H264_ARGS),
                                     stdout=subprocess.PIPE,
                                     stderr=subprocess.DEVNULL)
        threading.Thread(target=self.pump, daemon=True).start()

    def stop(self):
        if self.proc and self.proc.poll() is None:
            self.proc.kill()
            self.proc.wait()

    def pump(self):
        buf = b""
        seq = 0
        ts = 0
        step = 90000 // FPS
        stream = self.proc.stdout
        while True:
            chunk = stream.read1(65536) if hasattr(stream, "read1") else stream.read(65536)
            if not chunk:
                break
            buf += chunk
            # split on 00 00 01 start codes; hold back the last (possibly partial) NAL
            starts = []
            i = buf.find(b"\x00\x00\x01")
            while i != -1:
                starts.append(i)
                i = buf.find(b"\x00\x00\x01", i + 3)
            if len(starts) < 2:
                continue
            for a, b in zip(starts, starts[1:]):
                nal = buf[a + 3:b]
                while nal.endswith(b"\x00"):
                    nal = nal[:-1]
                if not nal:
                    continue
                seq, ts = self.handle_nal(nal, seq, ts, step)
            buf = buf[starts[-1]:]

    def handle_nal(self, nal, seq, ts, step):
        kind = nal[0] & 0x1F
        if kind == 7:
            self.sps = nal
            if self.pps:
                self.ready.set()
        elif kind == 8:
            self.pps = nal
            if self.sps:
                self.ready.set()
        vcl = kind in (1, 5)
        idr = kind == 5
        packets = []
        if len(nal) <= 1400:
            packets.append(nal)
        else:
            indicator = (nal[0] & 0xE0) | 28
            body = nal[1:]
            first = True
            while body:
                part, body = body[:1400], body[1400:]
                header = (0x80 if first else 0) | (0x40 if not body else 0) | kind
                packets.append(bytes([indicator, header]) + part)
                first = False
        with self.lock:
            clients = list(self.clients)
        for n, payload in enumerate(packets):
            last = vcl and n == len(packets) - 1
            for client in clients:
                client.send_rtp(payload, seq, ts, last, kind, idr)
            seq = (seq + 1) & 0xFFFF
        if vcl:
            ts = (ts + step) & 0xFFFFFFFF
        return seq, ts


SOURCES_LIVE = {}
SOURCES_LOCK = threading.Lock()


def source_for(path):
    key = path.strip("/").split("?")[0]
    with SOURCES_LOCK:
        src = SOURCES_LIVE.get(key)
        if src is None:
            src = Source(path)
            src.start()
            SOURCES_LIVE[key] = src
        return key, src


def release_source(key, client):
    with SOURCES_LOCK:
        src = SOURCES_LIVE.get(key)
        if not src:
            return
        with src.lock:
            if client in src.clients:
                src.clients.remove(client)
            empty = not src.clients
        if empty:
            src.stop()
            SOURCES_LIVE.pop(key, None)


class RtspClient:
    def __init__(self, conn, auth):
        self.conn = conn
        self.auth = auth
        self.send_lock = threading.Lock()
        self.playing = False
        self.channel = 0
        self.seen_idr = False
        self.key = None
        self.src = None
        self.ssrc = 0x53454E54

    def send_rtp(self, payload, seq, ts, marker, kind, idr):
        if not self.playing:
            return
        if not self.seen_idr:
            if kind in (7, 8) or idr:
                if idr or kind in (7, 8):
                    self.seen_idr = self.seen_idr or idr
            else:
                return
        header = struct.pack(">BBHII", 0x80, (0x80 if marker else 0) | 96, seq, ts, self.ssrc)
        packet = header + payload
        frame = b"$" + struct.pack(">BH", self.channel, len(packet)) + packet
        try:
            with self.send_lock:
                self.conn.sendall(frame)
        except OSError:
            self.playing = False

    def reply(self, code, text, cseq, headers=(), body=b""):
        lines = [f"RTSP/1.0 {code} {text}", f"CSeq: {cseq}"] + list(headers)
        if body:
            lines.append(f"Content-Length: {len(body)}")
        data = ("\r\n".join(lines) + "\r\n\r\n").encode() + body
        with self.send_lock:
            self.conn.sendall(data)

    def authorised(self, headers):
        if not self.auth:
            return True
        value = headers.get("authorization", "")
        if value.lower().startswith("basic "):
            try:
                return base64.b64decode(value[6:]).decode() == self.auth
            except Exception:
                return False
        return False

    def serve(self):
        f = self.conn.makefile("rb")
        try:
            while True:
                line = f.readline()
                if not line:
                    return
                if line.startswith(b"$"):  # stray interleaved data from client: skip
                    f.read(3)
                    continue
                request = line.decode(errors="replace").strip()
                if not request:
                    continue
                headers = {}
                while True:
                    h = f.readline().decode(errors="replace").strip()
                    if not h:
                        break
                    k, _, v = h.partition(":")
                    headers[k.strip().lower()] = v.strip()
                length = int(headers.get("content-length", "0") or 0)
                if length:
                    f.read(length)
                parts = request.split(" ")
                method, url = parts[0], parts[1] if len(parts) > 1 else "/"
                cseq = headers.get("cseq", "0")
                if not self.authorised(headers):
                    self.reply(401, "Unauthorized", cseq,
                               ['WWW-Authenticate: Basic realm="synth"'])
                    continue
                path = "/" + url.split("://", 1)[-1].partition("/")[2]
                path = path.split("/trackID")[0]
                if method == "OPTIONS":
                    self.reply(200, "OK", cseq,
                               ["Public: OPTIONS, DESCRIBE, SETUP, PLAY, TEARDOWN"])
                elif method == "DESCRIBE":
                    if lavfi_for(path) is None:
                        self.reply(404, "Not Found", cseq)
                        continue
                    key, src = source_for(path)
                    self.key, self.src = key, src
                    if not src.ready.wait(8):
                        self.reply(503, "Service Unavailable", cseq)
                        continue
                    sprop = base64.b64encode(src.sps).decode() + "," + base64.b64encode(src.pps).decode()
                    profile = src.sps[1:4].hex()
                    sdp = (
                        "v=0\r\no=- 0 0 IN IP4 127.0.0.1\r\ns=synth\r\nc=IN IP4 0.0.0.0\r\nt=0 0\r\n"
                        "m=video 0 RTP/AVP 96\r\na=rtpmap:96 H264/90000\r\n"
                        f"a=fmtp:96 packetization-mode=1;profile-level-id={profile};sprop-parameter-sets={sprop}\r\n"
                        "a=control:trackID=0\r\n"
                    ).encode()
                    self.reply(200, "OK", cseq,
                               ["Content-Type: application/sdp", f"Content-Base: {url.rstrip('/')}/"], sdp)
                elif method == "SETUP":
                    transport = headers.get("transport", "")
                    if "TCP" not in transport:
                        self.reply(461, "Unsupported Transport", cseq)
                        continue
                    rng = transport.partition("interleaved=")[2].split(";")[0]
                    self.channel = int(rng.split("-")[0]) if rng else 0
                    if self.src is None:
                        self.key, self.src = source_for(path)
                    self.reply(200, "OK", cseq, [
                        "Session: synth1",
                        f"Transport: RTP/AVP/TCP;unicast;interleaved={self.channel}-{self.channel + 1}"])
                elif method == "PLAY":
                    with self.src.lock:
                        self.src.clients.append(self)
                    self.playing = True
                    self.reply(200, "OK", cseq, ["Session: synth1", "Range: npt=0.000-"])
                elif method == "TEARDOWN":
                    self.reply(200, "OK", cseq, ["Session: synth1"])
                    return
                else:
                    self.reply(405, "Method Not Allowed", cseq)
        except (OSError, ValueError):
            pass
        finally:
            self.playing = False
            if self.key:
                release_source(self.key, self)
            try:
                self.conn.close()
            except OSError:
                pass


# --------------------------------------------------------------- MJPEG

def serve_mjpeg(conn, auth):
    try:
        data = b""
        while b"\r\n\r\n" not in data:
            chunk = conn.recv(4096)
            if not chunk:
                return
            data += chunk
        head = data.decode(errors="replace").split("\r\n")
        path = head[0].split(" ")[1]
        hdrs = {h.split(":", 1)[0].strip().lower(): h.split(":", 1)[1].strip()
                for h in head[1:] if ":" in h}
        if auth:
            ok = hdrs.get("authorization", "").lower().startswith("basic ") and \
                base64.b64decode(hdrs["authorization"][6:]).decode() == auth
            if not ok:
                conn.sendall(b'HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Basic realm="synth"\r\nContent-Length: 0\r\n\r\n')
                return
        spec = lavfi_for(path)
        if spec is None:
            conn.sendall(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n")
            return
        proc = subprocess.Popen(ffmpeg_cmd(spec, MJPEG_ARGS), stdout=subprocess.PIPE,
                                stderr=subprocess.DEVNULL)
        try:
            conn.sendall(b"HTTP/1.1 200 OK\r\nContent-Type: multipart/x-mixed-replace;boundary=frame\r\n"
                         b"Cache-Control: no-cache\r\nConnection: close\r\n\r\n")
            while True:
                chunk = proc.stdout.read1(65536) if hasattr(proc.stdout, "read1") else proc.stdout.read(65536)
                if not chunk:
                    break
                conn.sendall(chunk)
        finally:
            proc.kill()
            proc.wait()
    except OSError:
        pass
    finally:
        try:
            conn.close()
        except OSError:
            pass


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--mode", choices=["rtsp", "mjpeg"], default="rtsp")
    ap.add_argument("--port", type=int, default=0)
    ap.add_argument("--auth", default="", help="user:password for Basic auth (optional)")
    args = ap.parse_args()
    server = socket.socket()
    server.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    server.bind(("127.0.0.1", args.port))
    server.listen(16)
    print(f"PORT={server.getsockname()[1]}", flush=True)
    while True:
        conn, _ = server.accept()
        if args.mode == "rtsp":
            threading.Thread(target=RtspClient(conn, args.auth).serve, daemon=True).start()
        else:
            threading.Thread(target=serve_mjpeg, args=(conn, args.auth), daemon=True).start()


if __name__ == "__main__":
    try:
        main()
    except KeyboardInterrupt:
        pass
