"""An address where an Engine was (#1021): nobody is there, until it answers a PING again. No more of an Engine than that."""
import socket
import threading

from robot.api.deco import keyword, library


@library(scope="SUITE")
class AwayEngine:
    def __init__(self):
        self.port = self.server = None

    @keyword
    def an_address_where_nobody_is(self):
        with socket.socket() as s:
            s.bind(("127.0.0.1", 0))
            self.port = s.getsockname()[1]
        return f"127.0.0.1:{self.port}"

    @keyword
    def it_answers_again(self):
        self.server = socket.create_server(("127.0.0.1", self.port))
        threading.Thread(target=self._serve, args=(self.server,), daemon=True).start()

    @keyword
    def nobody_is_there_again(self):
        if self.server:
            self.server.close()
            self.server = None

    def _serve(self, server):
        while True:
            try:
                s, _ = server.accept()
            except OSError:
                return
            with s:
                s.settimeout(2)
                try:
                    if s.recv(200).startswith(b"REQ look PING"):
                        s.sendall(b"RES look 202 PING OK\r\n")
                except OSError:
                    pass
