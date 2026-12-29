"""A made-up Spotify for a real engine (#591): the engine's way out is a proxy here, which answers for accounts.spotify.com and api.spotify.com itself
and never passes anything on. The engine is told of a certificate made for the test. `net("up")` and so on: how the network is, see spotify_browser.mjs."""
import http.server, json, pathlib, shutil, socketserver, ssl, subprocess, threading

HERE = pathlib.Path(__file__).resolve().parent
TRACKS = {"4uLU6hMCjMI75M1A2tKUQC": "A song of Spotify", "7ouMYWpwJ422jRcDASZB7P": "Another song of Spotify"}


class Answers(http.server.BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def say(self, what):
        b = json.dumps(what).encode()
        self.send_response(200), self.send_header("Content-Type", "application/json"), self.send_header("Content-Length", str(len(b))), self.end_headers()
        self.wfile.write(b)

    def do_CONNECT(self):
        if not self.path.split(":")[0].endswith(".spotify.com") or self.server.spotify.state() != "up":
            return self.send_error(502)
        self.send_response(200), self.end_headers(), self.wfile.flush()
        self.request = self.server.spotify.tls.wrap_socket(self.connection, server_side=True)
        self.setup()
        self.handle()

    def do_POST(self):
        self.rfile.read(int(self.headers.get("Content-Length") or 0))
        self.say({"access_token": "made-up", "token_type": "Bearer", "expires_in": 3600})

    def do_GET(self):
        track = self.path.split("?")[0].rsplit("/", 1)[-1]
        if track in TRACKS:
            return self.say({"type": "track", "name": TRACKS[track], "artists": [{"name": "Nobody"}], "uri": f"spotify:track:{track}", "duration_ms": 180_000, "album": {"images": []}})
        self.say({"display_name": "Test", "id": "test"})


class Spotify:
    def __init__(self, engine, folder):
        self.dir = folder
        shutil.rmtree(folder, ignore_errors=True)
        folder.mkdir(parents=True)
        self.net("up")
        ssl_ = lambda *x: subprocess.run(["openssl", *map(str, x)], check=True, capture_output=True)
        ssl_("req", "-x509", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256", "-nodes", "-keyout", folder / "ca.key", "-out", folder / "ca.pem", "-days", "2", "-subj", "/CN=OV DJ test")
        ssl_("req", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256", "-nodes", "-keyout", folder / "key", "-out", folder / "csr", "-subj", "/CN=spotify")
        (folder / "ext").write_text("subjectAltName=DNS:accounts.spotify.com,DNS:api.spotify.com\nbasicConstraints=CA:FALSE\n")
        ssl_("x509", "-req", "-in", folder / "csr", "-CA", folder / "ca.pem", "-CAkey", folder / "ca.key", "-CAcreateserial", "-out", folder / "pem", "-days", "2", "-extfile", folder / "ext")
        self.tls = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        self.tls.load_cert_chain(folder / "pem", folder / "key")

        class Proxy(socketserver.ThreadingTCPServer):
            daemon_threads, spotify = True, self
        self.proxy = Proxy(("127.0.0.1", 0), Answers)
        threading.Thread(target=self.proxy.serve_forever, daemon=True).start()
        # logged in since before
        d = engine.dir / "data/spotify"
        d.mkdir(parents=True)
        (d / "app.json").write_text('{"client_id": "made-up"}')
        (d / "web-login.json").write_text('{"client_id": "made-up", "refresh": "made-up", "user": "Test"}')
        engine.proxy = f"http://127.0.0.1:{self.proxy.server_address[1]}"
        engine.env |= {"SSL_CERT_FILE": str(folder / "ca.pem"), "OVDJ_BROWSER": str(HERE / "spotify_browser.mjs"), "FAKE_SPOTIFY": str(folder / "net")}

    def net(self, how):
        (self.dir / "new").write_text(how)
        (self.dir / "new").rename(self.dir / "net")

    def state(self):
        return (self.dir / "net").read_text()

    def stop(self):
        self.proxy.shutdown(), self.proxy.server_close()
        shutil.rmtree(self.dir, ignore_errors=True)
