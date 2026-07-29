cmd_plugins() {

python3 <<'PY'
import json

with open("plugins/plugins.json") as f:
    p=json.load(f)

print()
print("============= PLUGINS =============")
print()

for plug in p["plugins"]:
    icon="ON " if plug["enabled"] else "OFF"
    print(f"{icon:3}  {plug['name']}")

print()
print("Total:",len(p["plugins"]))
PY

}
