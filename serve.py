"""Serves the dist/ folder at http://localhost:8000 (camera and WebGPU work on localhost).

Usage: python serve.py [port] [--no-browser]
"""
import http.server, os, socketserver, sys, webbrowser

args = [a for a in sys.argv[1:] if not a.startswith("--")]
PORT = int(args[0]) if args else 8000
# "--sem-navegador" is the old spelling, still accepted.
NO_BROWSER = "--no-browser" in sys.argv or "--sem-navegador" in sys.argv
os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), "dist"))

class Handler(http.server.SimpleHTTPRequestHandler):
    extensions_map = {**http.server.SimpleHTTPRequestHandler.extensions_map,
                      ".wasm": "application/wasm", ".js": "text/javascript"}
    def end_headers(self):
        # Never cache: every rebuild shows up on the next reload.
        self.send_header("Cache-Control", "no-store")
        super().end_headers()

class Server(socketserver.ThreadingTCPServer):
    # One slow request (the wasm, or someone through the tunnel) doesn't block the others.
    daemon_threads = True
    allow_reuse_address = True

with Server(("127.0.0.1", PORT), Handler) as httpd:
    url = f"http://localhost:{PORT}/"
    print(f"c h r o m e at {url}  (Ctrl+C to stop)", flush=True)
    if not NO_BROWSER:
        webbrowser.open(url)
    httpd.serve_forever()
