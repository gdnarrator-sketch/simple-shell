from http.server import *
class H(BaseHTTPRequestHandler):
    def a(s,c,b): s.send_response(c); s.send_header('Content-Type','text/plain; charset=utf-8'); s.send_header('Content-Length',str(len(b))); s.end_headers(); s.wfile.write(b)
    def do_GET(s): s.a(200,b'x'*300000 if s.path=='/big' else b'hello from here')
    def do_POST(s): s.a(201,b'POST '+s.headers['X-Color'].encode()+b' '+s.rfile.read(int(s.headers['Content-Length'])))
    def log_message(s,*a): pass
ThreadingHTTPServer(('127.0.0.1',8123),H).serve_forever()
