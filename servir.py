"""Serve a pasta dist/ em http://localhost:8000 (a câmera e o WebGPU funcionam em localhost).

Uso: python servir.py [porta] [--sem-navegador]
"""
import http.server, os, socketserver, sys, webbrowser

args = [a for a in sys.argv[1:] if not a.startswith("--")]
PORT = int(args[0]) if args else 8000
os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), "dist"))

class Handler(http.server.SimpleHTTPRequestHandler):
    extensions_map = {**http.server.SimpleHTTPRequestHandler.extensions_map,
                      ".wasm": "application/wasm", ".js": "text/javascript"}
    def end_headers(self):
        # Nunca guardar em cache: cada recompilação aparece no próximo recarregamento.
        self.send_header("Cache-Control", "no-store")
        super().end_headers()

class Server(socketserver.ThreadingTCPServer):
    # Um pedido lento (o wasm, ou alguém pelo túnel) não trava os outros.
    daemon_threads = True
    allow_reuse_address = True

with Server(("127.0.0.1", PORT), Handler) as httpd:
    url = f"http://localhost:{PORT}/"
    print(f"Bolha em {url}  (Ctrl+C para parar)", flush=True)
    if "--sem-navegador" not in sys.argv:
        webbrowser.open(url)
    httpd.serve_forever()
