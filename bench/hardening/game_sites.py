"""The sites that games are followed on, made up for a real engine (#467): its way out is a proxy here, which answers for them itself and never passes anything on.
The engine is told of a certificate made for the test. The games are those of ovcp/tests/feed: invented teams and players."""
import http.server, json, pathlib, shutil, socketserver, ssl, subprocess, threading, time

FEED = pathlib.Path(__file__).resolve().parents[2] / "ovcp/tests/feed"
HOSTS = ["www.profixio.com", "fibalivestats.dcd.shared.geniussports.com", "hosted.dcd.shared.geniussports.com", "elsewhere.test"]


def recorded(name, **other):
    """A recorded answer, with some of it changed."""
    text = (FEED / name).read_text()
    return json.dumps(json.loads(text) | other) if other else text


class Answers(http.server.BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def do_CONNECT(self):
        host = self.path.split(":")[0]
        if host not in HOSTS:
            return self.send_error(502)
        self.send_response(200), self.end_headers(), self.wfile.flush()
        self.request = self.server.sites.tls.wrap_socket(self.connection, server_side=True)
        self.setup()
        self.handle()

    def do_GET(self):
        s = self.server.sites
        page = "/schedule" in self.path or "/lx/" in self.path  # else it is a game's JSON
        try:
            code, body = s.pages(self.path) if page else s.answer
            if not page:
                s.read += 1
            if code == "hangs":
                time.sleep(body)
                return
            body = body.encode()
            self.send_response(code)
            if code == 302:
                self.send_header("Location", "https://elsewhere.test/x")
            self.send_header("Content-Length", str(len(body))), self.end_headers(), self.wfile.write(body)
        except OSError:  # the engine has given up
            pass


class Sites:
    """`answer`: what a game's JSON is now, a status and a body. `pages(path)`: the same for the other pages. `read`: how many times the JSON was asked for."""

    def __init__(self, engine, folder, answer, pages):
        self.dir, self.answer, self.pages, self.read = folder, answer, pages, 0
        shutil.rmtree(folder, ignore_errors=True)
        folder.mkdir(parents=True)
        ssl_ = lambda *x: subprocess.run(["openssl", *map(str, x)], check=True, capture_output=True)
        key = "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256", "-nodes", "-keyout"
        ssl_("req", "-x509", *key, folder / "ca.key", "-out", folder / "ca.pem", "-days", "2", "-subj", "/CN=OV DJ test")
        ssl_("req", *key, folder / "key", "-out", folder / "csr", "-subj", "/CN=sites")
        (folder / "ext").write_text(f"subjectAltName={','.join('DNS:' + h for h in HOSTS)}\nbasicConstraints=CA:FALSE\n")
        ssl_("x509", "-req", "-in", folder / "csr", "-CA", folder / "ca.pem", "-CAkey", folder / "ca.key", "-CAcreateserial", "-out", folder / "pem", "-days", "2", "-extfile", folder / "ext")
        self.tls = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        self.tls.load_cert_chain(folder / "pem", folder / "key")

        class Proxy(socketserver.ThreadingTCPServer):
            daemon_threads, sites = True, self
        self.proxy = Proxy(("127.0.0.1", 0), Answers)
        threading.Thread(target=self.proxy.serve_forever, daemon=True).start()
        engine.proxy = f"http://127.0.0.1:{self.proxy.server_address[1]}"
        engine.env |= {"SSL_CERT_FILE": str(folder / "ca.pem")}

    def stop(self):
        self.proxy.shutdown(), self.proxy.server_close()
        shutil.rmtree(self.dir, ignore_errors=True)
