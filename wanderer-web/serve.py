#!/usr/bin/env python3
"""Serve the browser build on http://localhost:8000.

A plain `python -m http.server` often serves .wasm as application/octet-stream,
which stops WebAssembly.instantiateStreaming and costs you a confusing console
error. This adds the one MIME type that matters.
"""
import http.server
import os
import socketserver

PORT = 8000
ROOT = os.path.dirname(os.path.abspath(__file__))


class Handler(http.server.SimpleHTTPRequestHandler):
    extensions_map = {
        **http.server.SimpleHTTPRequestHandler.extensions_map,
        ".wasm": "application/wasm",
        ".js": "text/javascript",
    }

    def __init__(self, *args, **kwargs):
        super().__init__(*args, directory=ROOT, **kwargs)


if __name__ == "__main__":
    os.chdir(ROOT)
    if not os.path.isdir(os.path.join(ROOT, "pkg")):
        print("no pkg/ yet - run build.ps1 (or build.sh) first")
        raise SystemExit(1)
    with socketserver.TCPServer(("", PORT), Handler) as httpd:
        print(f"Wanderer on http://localhost:{PORT}")
        print("Ctrl+C to stop")
        httpd.serve_forever()
