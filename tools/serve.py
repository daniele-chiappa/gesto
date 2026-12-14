"""A static server for the viewer: python3 -I tools/serve.py <root> <port>.

The wasm needs application/wasm; nothing is cached, so a rebuild shows at once.
"""
import functools
import http.server
import sys


class Handler(http.server.SimpleHTTPRequestHandler):
    extensions_map = {
        **http.server.SimpleHTTPRequestHandler.extensions_map,
        ".wasm": "application/wasm", ".js": "text/javascript", ".glb": "model/gltf-binary",
    }

    def end_headers(self):
        self.send_header("Cache-Control", "no-store")
        super().end_headers()


root, port = sys.argv[1], int(sys.argv[2])
http.server.ThreadingHTTPServer(("", port), functools.partial(Handler, directory=root)).serve_forever()
