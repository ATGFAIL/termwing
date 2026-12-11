"""Offline integration checks. Only touch files inside a temporary workspace."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

binary = str(Path(sys.argv[1]).resolve())
init = {"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"smoke","version":"1"}}

def request(method,params,seq=1):
    return {"jsonrpc":"2.0","id":seq,"method":method,"params":params}

def stdio(root):
    home=root.parent/"home"
    (home/"tmp").mkdir(parents=True)
    env={"PATH":os.environ["PATH"], "TERMWING_SHELL_HOME":str(home)}
    with subprocess.Popen([binary, "stdio"], env=env, cwd=root, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as child:
        def send(msg):
            child.stdin.write(json.dumps(msg)+"\n")
            child.stdin.flush()
            if "id" in msg:
                res = json.loads(child.stdout.readline())
                assert 'result' in res, res
                return res["result"]
        assert send(request("initialize",init))["serverInfo"]["name"]=="termwing"
        send({"jsonrpc":"2.0","method":"notifications/initialized"})
        names = {t["name"] for t in send(request("tools/list",{},2))["tools"]}
        assert names==set("read write list edit search glob exec jobs session".split()),names
        def call(name, fail=False, **args):
            r=send(request("tools/call",{"name":name,"arguments":args},3))
            assert bool(r.get("isError"))==fail,(name,r)
            return r["content"][0]["text"]
        call("write",path="a.txt",text="hello\nworld")
        call("write",True,path="a.txt",text="oops")
        call("edit",path="a.txt",old="world",new="Termwing")
        assert "2: Termwing" in call("read",path="a.txt",start=2)
        assert "a.txt" in call("list")
        assert "Termwing" in call("read",path=str(root/"a.txt"))
        call("write",path="~/scratch",text="home")
        call("edit",path=str(home/"scratch"),old="home",new="ok")
        assert "ok" in call("read",path="~/scratch")
        assert "scratch" in call("list",path="~")
        assert "scratch" in call("glob",path=str(home),pattern="*")
        assert "scratch" in call("search",path="~",query="ok")
        (home/"outside").symlink_to(root.parent)
        for path in ("~/../secret","~/outside/secret",str(root/".."/"secret"),str(root.parent/"workspace2"/"secret")):
            call("read",True,path=path)
            call("write",True,path=path,text="wrong",overwrite=True)
        assert "a.txt:2" in call("search",query="Termwing")
        assert "a.txt" in call("glob",pattern="**/*.txt")
        (root/"outside").symlink_to(root.parent)
        for path in ("../secret","outside/secret","/etc/passwd"):
            call("read",True,path=path)
            call("write",True,path=path,text="wrong",overwrite=True)
        assert (root.parent/"secret").read_text()=="safe"
        assert json.loads(call("exec",command="printf OK"))["output"]=="OK"
        assert json.loads(call("exec",command='printf "%s:%s" "$HOME" "$TMPDIR"'))["output"]==f"{home}:{home}/tmp"
        assert json.loads(call("exec",True,command="sleep 3",timeout_secs=1))["status"]=="timeout"
        res=json.loads(call("exec",command="sleep 20",background=True))
        call("jobs",id=res["id"],action="cancel")
        sid=json.loads(call("session",input="n=42"))["id"]
        call("session",id=sid,input="echo $n")
        for _ in range(50):
            if "42" in json.loads(call("jobs",action="status",id=sid))["output"]:
                break
            time.sleep(.05)
        else:
            raise AssertionError("shell state lost")
        call("jobs",id=sid,action="cancel")
        child.stdin.close()
        assert child.wait(5)==0
        print("PASS stdio, nine tools, paths, timeout, session, cancellation")

if __name__=="__main__":
    with tempfile.TemporaryDirectory() as d:
        base=Path(d)
        (base/"secret").write_text("safe")
        (base/"work").mkdir()
        stdio(base/"work")
        import oauth
        oauth.local(binary,base)
