cmd_brief() {

python3 <<'PY'
import os
import subprocess
from pathlib import Path

def run(cmd):
    try:
        return subprocess.check_output(cmd, shell=True, text=True).strip()
    except:
        return ""

root=Path(".")

rust=len(list(root.rglob("*.rs")))
shell=len(list(root.rglob("*.sh")))
docs=len(list(root.rglob("*.md")))
plugins=len(list((root/"plugins").glob("*")))

health=100

if run("git status --porcelain"):
    health-=5

website=run("curl -Ls -o /dev/null -w '%{http_code}' https://macksie.com")

print()
print("="*60)
print("              ENGINEERING BRIEF")
print("="*60)
print()
print(f"Health          : {health}%")
print(f"Website         : {website}")
print(f"Rust Files      : {rust}")
print(f"Shell Files     : {shell}")
print(f"Documentation   : {docs}")
print(f"Plugins         : {plugins}")
print()

ideas=[]

if docs<10:
    ideas.append("Expand documentation.")

if plugins<10:
    ideas.append("Build more plugins.")

if rust<50:
    ideas.append("Move shell features into Rust.")

ideas.append("Connect local AI to Command Center.")
ideas.append("Create desktop dashboard.")
ideas.append("Add voice interface.")

print("Recommended Work")
print("----------------")

for i,x in enumerate(ideas,1):
    print(f"{i}. {x}")

print()
PY

}
