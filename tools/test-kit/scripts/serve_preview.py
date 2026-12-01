"""Static server for the preview test page with explicit MIME types
(Windows registry sometimes maps .js to text/plain, which blocks module scripts)."""
import functools
import http.server
import sys

root, port = sys.argv[1], int(sys.argv[2])
handler = functools.partial(http.server.SimpleHTTPRequestHandler, directory=root)
handler.func.extensions_map = {**handler.func.extensions_map, ".js": "text/javascript", ".mjs": "text/javascript",
                               ".mp4": "video/mp4", ".wav": "audio/wav", ".html": "text/html", ".json": "application/json"}
print(f"serving {root} on http://localhost:{port}")
http.server.ThreadingHTTPServer(("127.0.0.1", port), handler).serve_forever()
