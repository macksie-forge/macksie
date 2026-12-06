cmd_roadmap() {

python3 <<'PY'
import json

with open(".macksie/roadmap.json") as f:
    r=json.load(f)

print()
print("============== ROADMAP ==============")
print()
print("Mission :",r["mission"])
print("Current :",r["current"])
print()

for m in r["milestones"]:
    print(f'{m["progress"]:3}%  {m["name"]}')
PY

}
