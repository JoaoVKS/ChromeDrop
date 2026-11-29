"""Serve a pasta dist/ em http://localhost:8000 (a câmera e o WebGPU funcionam em localhost)."""
import http.server, os, socketserver, webbrowser

PORT = 8000
os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), "dist"))

class Handler(http.server.SimpleHTTPRequestHandler):
    extensions_map = {**http.server.SimpleHTTPRequestHandler.extensions_map,
                      ".wasm": "application/wasm", ".js": "text/javascript"}
    def end_headers(self):
        self.send_header("Cache-Control", "no-store")
        super().end_headers()

with socketserver.TCPServer(("127.0.0.1", PORT), Handler) as httpd:
    url = f"http://localhost:{PORT}/"
    print(f"Bolha em {url}  (Ctrl+C para parar)")
    webbrowser.open(url)
    httpd.serve_forever()
