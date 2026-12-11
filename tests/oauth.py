"""OAuth integration tests using Python's standard library. Do not follow redirects."""
import base64
import hashlib
import http.client as client_http
import json
import os
import re
import secrets
import socket
import subprocess
import time
from urllib.parse import urlsplit, urlencode, parse_qs

CALLBACK = "https://claude.ai/api/mcp/auth_callback"


def exercise(issuer, pair, revoke, remote=False):
    origin = urlsplit(issuer)
    resource = issuer + "/mcp"

    def http(path, data=None, *, form=False, token=None, status=200, extra=None):
        connection = (client_http.HTTPSConnection if origin.scheme == "https" else client_http.HTTPConnection)(origin.netloc, timeout=15)
        headers = {"Accept": "application/json, text/event-stream"}
        body = None
        if data is not None:
            body = urlencode(data) if form else json.dumps(data)
            headers["Content-Type"] = "application/x-www-form-urlencoded" if form else "application/json"
        if token:
            headers["Authorization"] = "Bearer " + token
        headers.update(extra or {})
        connection.request("GET" if data is None else "POST", path, body, headers)
        response = connection.getresponse()
        result = response.read()
        connection.close()
        assert response.status == status, (path.split("?")[0], response.status, status)
        if path.startswith("/authorize?") and status == 200:
            assert response.headers.get("Referrer-Policy") == "strict-origin"
        if status == 303:
            return response.headers["Location"]
        if status == 401:
            assert "resource_metadata" in response.headers.get("WWW-Authenticate","")
        if "application/json" in response.headers.get("Content-Type",""):
            return json.loads(result)
        return result.decode()

    init = {"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"Termwing-smoke","version":"1.0"}}}
    http("/mcp", init, status=401)
    http("/mcp", init, token="invalid", status=401)
    http("/mcp", init, extra={"Origin":"https://invalid.example"}, status=403)
    if not remote:
        http("/health", extra={"Host":"invalid.example"},status=421)
    assert http("/.well-known/oauth-protected-resource/mcp")["resource"]==resource
    assert http("/.well-known/oauth-authorization-server")["code_challenge_methods_supported"]==["S256"]
    http("/register", {"redirect_uris":["https://invalid.example"]}, status=400)
    client = http("/register", {"redirect_uris":[CALLBACK],"token_endpoint_auth_method":"none"}, status=201)["client_id"]
    verifier = secrets.token_urlsafe(48)
    challenge = base64.urlsafe_b64encode(hashlib.sha256(verifier.encode()).digest()).decode().rstrip("=")
    auth = {"client_id":client,"redirect_uri":CALLBACK,"response_type":"code","code_challenge_method":"S256","code_challenge":challenge,"state":"state+&?","resource":resource,"scope":"mcp offline_access"}

    def authorize(params, status=200):
        return http("/authorize?"+urlencode(params), status=status)

    authorize(dict(auth, redirect_uri="https://invalid.example"), 400)
    authorize(dict(auth, code_challenge_method="plain"), 400)
    authorize(dict(auth, resource=issuer+"/other"),400)
    flow = re.search(r'name="flow" value="([^"]+)"',authorize(auth))[1]
    origin_header = {"Origin":issuer}
    http("/authorize", {"flow":flow,"pairing":"wrong"}, form=True, status=403, extra={"Origin":"null"})
    http("/authorize", {"flow":flow,"pairing":"wrong"}, form=True, status=403, extra=origin_header)
    proof = pair()
    redirect = http("/authorize", {"flow":flow,"pairing":proof},form=True,status=303,extra=origin_header)
    assert redirect.split("?")[0] == CALLBACK
    result = parse_qs(urlsplit(redirect).query)
    assert result["state"] == [auth["state"]]
    other = re.search(r'name="flow" value="([^"]+)"',authorize(auth))[1]
    http("/authorize", {"flow":other,"pairing":proof},form=True,status=403,extra=origin_header)
    exchange = {"code":result["code"][0],"client_id":client,"redirect_uri":CALLBACK,"code_verifier":verifier,"resource":resource,"grant_type":"authorization_code"}
    http("/token", dict(exchange,code_verifier=secrets.token_urlsafe(48)), form=True,status=400)
    tokens = http("/token",exchange,form=True)
    http("/token",exchange,form=True,status=400)
    access = tokens["access_token"]
    assert http("/mcp",init,token=access)["result"]["serverInfo"]["name"]=="termwing"
    tools = http("/mcp",{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}},token=access)
    assert len(tools["result"]["tools"])==9
    def call(name, args):
        r = http("/mcp", {"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":name,"arguments":args}},token=access)
        assert not r["result"].get("isError"), (name,r["result"]["content"][0]["text"][:180])
        return r["result"]["content"][0]["text"]
    assert json.loads(call("exec",{"command":"printf termwing-ok"}))["output"]=="termwing-ok"
    if remote:
        assert "hello.txt" in call("list",{})
        assert "Termwing" in call("read",{"path":"hello.txt"})
        assert json.loads(call("exec",{"command":"test ! -e /home && test ! -r /root && test ! -e /etc/termwing && test ! -e /proc/1/environ && test \"$(id -u)\" != 0"}))["exit"]==0
    refresh = {"client_id":client,"grant_type":"refresh_token","refresh_token":tokens["refresh_token"]}
    updated=http("/token",refresh,form=True)
    http("/mcp",init,token=access,status=401)
    http("/mcp",init,token=updated["access_token"])
    http("/token",refresh,form=True,status=400)
    http("/mcp",init,token=updated["access_token"],status=401)
    revoke()
    print("PASS discovery, OAuth, wrong origin, redirect, PKCE, one-time grants, 9 tools, exec, refresh, replay")


def local(binary, base):
    with socket.socket() as sock:
        sock.bind(("127.0.0.1",0))
        port=sock.getsockname()[1]
    origin=f"http://127.0.0.1:{port}"
    env={"PATH":os.environ["PATH"], "TERMWING_ORIGIN":origin, "TERMWING_PORT":str(port), "TERMWING_STATE":str(base/"state"), "TERMWING_WORKSPACE":str(base/"work")}
    def cli(action):
        return subprocess.check_output([binary,action],env=env,text=True).strip()
    with subprocess.Popen([binary,"serve"], env=env) as server:
        try:
            for _ in range(60):
                if server.poll() is not None:
                    raise RuntimeError("Server exited")
                try:
                    socket.create_connection(("127.0.0.1",port),.5).close()
                    break
                except ConnectionRefusedError:
                    time.sleep(.05)
            exercise(origin,lambda:cli("pair"),lambda:cli("revoke"))
        finally:
            server.terminate()
            server.wait(5)
